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
/// How far out of a cavern's mouth the open ground is still in sight from inside, in px.
const MOUTH: u8 = 10;
/// Seen from inside, rock round the hollow is drawn this many px deep, and walls facing the camera no higher than
/// FAR_CAP slices (about a person and a half), so the hollow itself stays in view.
/// Px toward the camera from the walker past which every wall is cut to a stub.
const FRONT: f32 = 8.0;
const WALL: i32 = 4;
const FAR_CAP: u8 = 30;
const OPEN_CAP: u8 = 46;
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
    /// Columns and rows of the plan.
    pub n: usize,
    /// Big caves: the middle of each hall, and the skylights (middle, radius).
    pub halls: Vec<[f32; 2]>,
    pub skylights: Vec<([f32; 2], f32)>,
    /// Where the way in opens out of the cliff, and its end inside.
    pub mouth: ([f32; 2], [f32; 2]),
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
        let seed_at_f = [seed_at.0 as f32, seed_at.1 as f32];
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
        // The crystal's edge is ragged px by px; as a wall that is a row of one-px pillars and slots, read as dark
        // vertical streaks. A few passes of a majority vote (and a wider one) round it off into a wall with bays.
        for r in [1i32, 2, 2, 1] {
            let before = hall.clone();
            let need = ((2 * r + 1) * (2 * r + 1) / 2 + 1) as usize;
            for y in r as usize..n - r as usize {
                for x in r as usize..n - r as usize {
                    let mut k = 0;
                    for dy in -r..=r {
                        for dx in -r..=r {
                            k += before[(y as i32 + dy) as usize * n + (x as i32 + dx) as usize] as usize;
                        }
                    }
                    hall[y * n + x] = k >= need && (before[y * n + x] || deep(x, y, &top));
                }
            }
        }
        let cells = hall.iter().filter(|&&h| h).count();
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
        Cave { top, hollow, sky, hall_cells: cells, n, halls: vec![seed_at_f], skylights: vec![(SKYLIGHT, SKY_R)], mouth: ([0.0, TUNNEL_Y], [seed_at.0 as f32, TUNNEL_Y]) }
    }

    /// A big cavern: a rock `n` px across with `halls` crystal-grown halls deep inside, joined by winding tunnels
    /// (each hall to its nearest neighbour already joined, so they make one tree), one or two skylights over each
    /// hall, and a way in from the west cliff to the nearest hall. Ceilings: halls about 44 slices, tunnels 30-38.
    pub fn big(seed: u32, n: usize, halls: usize) -> Cave {
        let c = n as f32 * 0.5;
        let mut top = vec![0f32; n * n];
        let radius = n as f32 * 0.44;
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (x as f32 - c, y as f32 - c);
                let ang = dy.atan2(dx);
                let r = radius + radius * 0.14 * (fbm(ang.cos() * 1.6 + 5.0, ang.sin() * 1.6 + 5.0, seed) - 0.5) * 2.0
                    + 5.0 * (fbm(x as f32 / 11.0, y as f32 / 11.0, seed + 7) - 0.5);
                let depth = r - (dx * dx + dy * dy).sqrt();
                let roll = 5.0 * (fbm(x as f32 / 26.0, y as f32 / 26.0, seed + 3) - 0.5);
                let rise = if depth > 0.0 { (TOP + roll) * smooth(0.0, 30.0, depth) } else { 0.0 };
                let step = 11.0;
                let k = (rise / step).floor();
                let f = rise / step - k;
                let t = if depth > 0.0 { (k + smooth(0.55, 0.95, f)) * step } else { 0.0 };
                top[y * n + x] = if t < 1.0 { 0.0 } else { t };
            }
        }
        let mut rng = seed.wrapping_mul(2_654_435_761) | 1;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            (rng as f32) / (u32::MAX as f32)
        };
        let solid_top = |x: f32, y: f32, top: &Vec<f32>| -> bool {
            let (xi, yi) = (x as usize, y as usize);
            xi < n && yi < n && top[yi * n + xi] > TOP - 8.0
        };
        // hall middles: spread through the deep rock, apart from each other
        let mut middles: Vec<[f32; 2]> = Vec::new();
        let mut tries = 0;
        while middles.len() < halls && tries < 4000 {
            tries += 1;
            let a = next() * std::f32::consts::TAU;
            let r = radius * 0.62 * next().sqrt();
            let p = [c + a.cos() * r, c + a.sin() * r];
            let room = (0..12).all(|k| {
                let b = k as f32 * 0.5236;
                solid_top(p[0] + b.cos() * 26.0, p[1] + b.sin() * 26.0, &top)
            });
            if room && middles.iter().all(|m| ((m[0] - p[0]).powi(2) + (m[1] - p[1]).powi(2)).sqrt() > radius * 0.42) {
                middles.push(p);
            }
        }
        // each hall a crystal grown from its middle; each its own size and compactness
        let mut hall = vec![false; n * n];
        let mut hall_of = vec![u8::MAX; n * n];
        for (h, m) in middles.iter().enumerate() {
            let target = (2200.0 + 3000.0 * next()) as usize;
            let compact = 1.6 + 1.2 * next();
            let (mx, my) = (m[0] as usize, m[1] as usize);
            hall[my * n + mx] = true;
            hall_of[my * n + mx] = h as u8;
            let mut grown = 1;
            let mut frontier: Vec<usize> = Vec::new();
            let mut weights: Vec<f32> = Vec::new();
            let reach = 56i32;
            while grown < target {
                frontier.clear();
                weights.clear();
                let mut total = 0.0;
                for y in (my as i32 - reach).max(1)..(my as i32 + reach).min(n as i32 - 1) {
                    for x in (mx as i32 - reach).max(1)..(mx as i32 + reach).min(n as i32 - 1) {
                        let i = y as usize * n + x as usize;
                        if hall[i] || !solid_top(x as f32, y as f32, &top) {
                            continue;
                        }
                        let k = [i - 1, i + 1, i - n, i + n].iter().filter(|&&j| hall_of[j] == h as u8).count();
                        if k == 0 {
                            continue;
                        }
                        let w = ((k + 1) as f32).powf(compact) * (2.0 * fbm(x as f32 / 14.0, y as f32 / 14.0, seed + 11 + h as u32)).exp();
                        total += w;
                        frontier.push(i);
                        weights.push(total);
                    }
                }
                if frontier.is_empty() {
                    break;
                }
                for _ in 0..30 {
                    let pick = next() * total;
                    let j = weights.partition_point(|&w| w < pick).min(frontier.len() - 1);
                    let i = frontier[j];
                    if !hall[i] {
                        hall[i] = true;
                        hall_of[i] = h as u8;
                        grown += 1;
                    }
                }
            }
        }
        // round the crystals' ragged edges (as in `new`)
        for r in [1i32, 2, 2, 1] {
            let before = hall.clone();
            let need = ((2 * r + 1) * (2 * r + 1) / 2 + 1) as usize;
            for y in r as usize..n - r as usize {
                for x in r as usize..n - r as usize {
                    let mut k = 0;
                    for dy in -r..=r {
                        for dx in -r..=r {
                            k += before[(y as i32 + dy) as usize * n + (x as i32 + dx) as usize] as usize;
                        }
                    }
                    hall[y * n + x] = k >= need && (before[y * n + x] || solid_top(x as f32, y as f32, &top));
                }
            }
        }
        let mut hollow = vec![0f32; n * n];
        for y in 0..n {
            for x in 0..n {
                if hall[y * n + x] {
                    hollow[y * n + x] = HALL_CEIL + 3.0 * (fbm(x as f32 / 7.0, y as f32 / 7.0, seed + 5) - 0.5);
                }
            }
        }
        // tunnels: a winding bore from one point to another, `half` px either side, ceiling `ceil`
        let bore = |from: [f32; 2], to: [f32; 2], half: f32, ceil: f32, wind: u32, hollow: &mut Vec<f32>, top: &Vec<f32>| {
            let d = [to[0] - from[0], to[1] - from[1]];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1.0);
            let side = [-d[1] / len, d[0] / len];
            let steps = (len * 2.0) as usize;
            for s in 0..=steps {
                let u = s as f32 / steps as f32;
                let sway = (u * std::f32::consts::PI).sin() * len * 0.18 * (fbm(u * 3.0, wind as f32, seed + 41) - 0.5) * 2.0;
                let p = [from[0] + d[0] * u + side[0] * sway, from[1] + d[1] * u + side[1] * sway];
                let w = half * (0.8 + 0.4 * fbm(u * 6.0, wind as f32 + 0.5, seed + 43));
                let r = w.ceil() as i32;
                for dy in -r..=r {
                    for dx in -r..=r {
                        if (dx * dx + dy * dy) as f32 > w * w {
                            continue;
                        }
                        let (x, y) = (p[0] as i32 + dx, p[1] as i32 + dy);
                        if x < 0 || y < 0 || x >= n as i32 || y >= n as i32 {
                            continue;
                        }
                        let i = y as usize * n + x as usize;
                        if top[i] > 0.0 {
                            hollow[i] = hollow[i].max(ceil);
                        }
                    }
                }
            }
        };
        let mut joined = vec![0usize];
        while joined.len() < middles.len() {
            let mut best = (f32::MAX, 0, 0);
            for &a in &joined {
                for b in 0..middles.len() {
                    if joined.contains(&b) {
                        continue;
                    }
                    let d = ((middles[a][0] - middles[b][0]).powi(2) + (middles[a][1] - middles[b][1]).powi(2)).sqrt();
                    if d < best.0 {
                        best = (d, a, b);
                    }
                }
            }
            let ceil = 30.0 + 8.0 * next();
            bore(middles[best.1], middles[best.2], 4.0 + 2.5 * next(), ceil, best.2 as u32, &mut hollow, &top);
            joined.push(best.2);
        }
        // the way in: from beyond the west cliff to the nearest hall
        let west = middles.iter().copied().min_by(|a, b| a[0].total_cmp(&b[0])).unwrap_or([c, c]);
        let mouth_out = [2.0, west[1]];
        bore(mouth_out, west, 5.5, 36.0, 99, &mut hollow, &top);
        // skylights: a shaft or two over each hall, away from its edge
        let mut sky = vec![false; n * n];
        let mut skylights = Vec::new();
        for (h, m) in middles.iter().enumerate() {
            let count = 1 + (next() < 0.5) as usize;
            for k in 0..count {
                let mut at = *m;
                for _ in 0..40 {
                    let a = next() * std::f32::consts::TAU;
                    let r = 6.0 + 14.0 * next();
                    let p = [m[0] + a.cos() * r, m[1] + a.sin() * r];
                    let ok = (0..8).all(|q| {
                        let b = q as f32 * 0.785;
                        let (x, y) = ((p[0] + b.cos() * 12.0) as usize, (p[1] + b.sin() * 12.0) as usize);
                        x < n && y < n && hall[y * n + x]
                    });
                    if ok && skylights.iter().all(|s: &([f32; 2], f32)| ((s.0[0] - p[0]).powi(2) + (s.0[1] - p[1]).powi(2)).sqrt() > 22.0) {
                        at = p;
                        break;
                    }
                }
                let rad = 5.0 + 4.0 * next() - k as f32;
                skylights.push((at, rad));
                let _ = h;
            }
        }
        for y in 0..n {
            for x in 0..n {
                let (fx, fy) = (x as f32, y as f32);
                for (p, r) in &skylights {
                    let wob = r + 1.5 * (fbm(fx / 3.0, fy / 3.0, seed + 13) - 0.5);
                    if (fx - p[0]).powi(2) + (fy - p[1]).powi(2) < wob * wob && hollow[y * n + x] > 0.0 {
                        sky[y * n + x] = true;
                    }
                }
            }
        }
        let cells = hall.iter().filter(|&&h| h).count();
        Cave { top, hollow, sky, hall_cells: cells, n, halls: middles, skylights, mouth: (mouth_out, west) }
    }

    fn at(&self, x: i32, y: i32) -> usize {
        y as usize * self.n + x as usize
    }

    pub fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        if x < 0 || y < 0 || z < 0 || x >= self.n as i32 || y >= self.n as i32 {
            return false;
        }
        let i = self.at(x, y);
        let zf = z as f32;
        // the floor: one slice of stone wherever the rock stands, the hollow and the skylights' shafts too, so lamps and
        // sunbeams have something to fall on
        if z == 0 && self.top[i] > 0.0 {
            return true;
        }
        zf < self.top[i] && !self.sky[i] && zf >= self.hollow[i]
    }

    /// The height one stands at here: in the hollow (`under`) the floor, otherwise the rock's top.
    pub fn ground(&self, p: [f32; 2], under: bool) -> f32 {
        let (x, y) = (p[0].round() as i32, p[1].round() as i32);
        if x < 0 || y < 0 || x >= self.n as i32 || y >= self.n as i32 {
            return 0.0;
        }
        let i = self.at(x, y);
        if under || self.sky[i] || self.hollow[i] >= self.top[i] { 0.0 } else { self.top[i].floor() }
    }

    /// What can be seen from `at` (standing in the hollow), as `Scene::sight`: the air one could walk or look
    /// into from there without passing rock, out to `reach` px, flooded cell by cell; the rock round it stands to
    /// the ceiling where its face looks at the camera (`toward`: the way to the camera across the world, length 1)
    /// and as a stub of `knee` slices where it stands between. `seen` remembers every cell ever in sight.
    pub fn sight(&self, at: [f32; 2], toward: [f32; 2], reach: f32, knee: u8, seen: &mut Vec<bool>) -> susuki::scene::Sight {
        let n = self.n as i32;
        if seen.len() != self.n * self.n {
            *seen = vec![false; self.n * self.n];
        }
        let air = |i: usize| self.top[i] <= 0.0 || self.sky[i] || self.hollow[i] > 0.0;
        // open to the sky: no roof to leave out, but the rock at its rim is cut as low as the hall's ceiling, or the
        // rim's high slices, a px out where the stack meets the cell under it, stand up as thin posts
        let ceiling = |i: usize| if self.top[i] <= 0.0 || self.sky[i] || self.hollow[i] >= self.top[i] { OPEN_CAP } else { self.hollow[i].ceil().min(254.0) as u8 };
        let mut inside = vec![false; self.n * self.n];
        let (sx, sy) = (at[0].round() as i32, at[1].round() as i32);
        let mut queue = std::collections::VecDeque::new();
        if sx >= 0 && sy >= 0 && sx < n && sy < n && air(self.at(sx, sy)) {
            inside[self.at(sx, sy)] = true;
            queue.push_back((sx, sy));
        }
        // the cavern: hollow under rock (and the skylight's shaft); out of its mouths a few px of open ground
        let cavern = |i: usize| self.sky[i] || (self.hollow[i] > 0.0 && self.top[i] > self.hollow[i]);
        let mut out_of = vec![0u8; self.n * self.n];
        while let Some((x, y)) = queue.pop_front() {
            let from = self.at(x, y);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = (x + dx, y + dy);
                if a < 0 || b < 0 || a >= n || b >= n {
                    continue;
                }
                let (fx, fy) = ((a - sx) as f32, (b - sy) as f32);
                let j = self.at(a, b);
                if inside[j] || !air(j) || fx * fx + fy * fy > reach * reach {
                    continue;
                }
                if !cavern(j) {
                    out_of[j] = if cavern(from) { 1 } else { out_of[from] + 1 };
                    if out_of[j] > MOUTH {
                        continue;
                    }
                }
                inside[j] = true;
                queue.push_back((a, b));
            }
        }
        let mut cells = vec![[0u8, 0u8]; self.n * self.n];
        for y in 0..n {
            for x in 0..n {
                let i = self.at(x, y);
                if inside[i] {
                    cells[i] = [ceiling(i), 1];
                    continue;
                }
                // rock next to the air in sight: a wall
                let mut cap: Option<u8> = None;
                // the way the wall's face looks: toward the air in sight round it. A band WALL px thick is drawn,
                // so the cut shows the rock's section, not a shell one px thin
                let mut face = [0f32; 2];
                let w = WALL + 2;
                for dy in -w..=w {
                    for dx in -w..=w {
                        let (a, b) = (x + dx, y + dy);
                        if a >= 0 && b >= 0 && a < n && b < n && inside[self.at(a, b)] {
                            let d2 = (dx * dx + dy * dy) as f32;
                            face[0] += dx as f32 / d2;
                            face[1] += dy as f32 / d2;
                            if dx.abs() <= WALL && dy.abs() <= WALL {
                                cap = Some(cap.unwrap_or(0).max(ceiling(self.at(a, b)).min(FAR_CAP)));
                            }
                        }
                    }
                }
                let Some(cap) = cap else { continue };
                // a face turned toward the camera, or side on, stands; one turned away is seen from behind: a stub
                let len = (face[0] * face[0] + face[1] * face[1]).sqrt().max(1e-3);
                let faces = (face[0] * toward[0] + face[1] * toward[1]) / len > -0.35;
                // and whatever stands between the walker and the camera (another tunnel's far wall, a hall's
                // rim) is cut to a stub however it faces: it would hide them
                let before = (x - sx) as f32 * toward[0] + (y - sy) as f32 * toward[1] > FRONT;
                cells[i] = [if faces && !before { cap } else { knee }, 1];
            }
        }
        // A wall ends in one line, not a comb: each wall cell's cap is the mean of the wall caps round it, so the
        // cut slopes down from the far side's height to the near side's stub.
        let raw = cells.clone();
        for y in 0..n {
            for x in 0..n {
                let i = self.at(x, y);
                if raw[i][1] != 1 || inside[i] {
                    continue;
                }
                let (mut sum, mut count) = (0u32, 0u32);
                for dy in -3..=3i32 {
                    for dx in -3..=3i32 {
                        let (a, b) = (x + dx, y + dy);
                        if a >= 0 && b >= 0 && a < n && b < n {
                            let j = self.at(a, b);
                            if raw[j][1] == 1 && !inside[j] {
                                sum += raw[j][0] as u32;
                                count += 1;
                            }
                        }
                    }
                }
                // and steps down going back from the face, so no face is lower than the rock behind it (which would
                // show the rock's dark core through the gap as a streak)
                let mut d = WALL + 1;
                for dy in -WALL..=WALL {
                    for dx in -WALL..=WALL {
                        let (a, b) = (x + dx, y + dy);
                        if a >= 0 && b >= 0 && a < n && b < n && inside[self.at(a, b)] {
                            d = d.min(dx.abs().max(dy.abs()));
                        }
                    }
                }
                cells[i][0] = ((sum / count.max(1)) as i32 - (d - 1) * 4).max(1) as u8;
            }
        }
        for i in 0..self.n * self.n {
            if cells[i][1] == 1 {
                seen[i] = true;
            } else if seen[i] {
                // remembered: the plan of the place, floors and walls cut low
                cells[i] = [if air(i) { 0 } else { knee }, 2];
            }
        }
        susuki::scene::Sight { cols: self.n as u32, rows: self.n as u32, cell: 1.0, cells, fade: 0.0 }
    }

    /// Under the rock here (in the hollow, not the open shaft of a skylight or a trench open to the sky).
    pub fn covered(&self, p: [f32; 2]) -> bool {
        let (x, y) = (p[0].round() as i32, p[1].round() as i32);
        if x < 0 || y < 0 || x >= self.n as i32 || y >= self.n as i32 {
            return false;
        }
        let i = self.at(x, y);
        self.hollow[i] > 0.0 && self.top[i] > self.hollow[i] && !self.sky[i]
    }

    /// In the cavern: under the rock, or in the open shaft of a skylight inside it.
    pub fn in_cavern(&self, p: [f32; 2]) -> bool {
        let (x, y) = (p[0].round() as i32, p[1].round() as i32);
        if x < 0 || y < 0 || x >= self.n as i32 || y >= self.n as i32 {
            return false;
        }
        let i = self.at(x, y);
        self.sky[i] || self.hollow[i] > 0.0 && self.top[i] > self.hollow[i]
    }

    /// Something solid above this place at height z: the light of the sky does not reach it.
    fn roofed(&self, x: i32, y: i32, z: i32) -> bool {
        let i = self.at(x, y);
        !self.sky[i] && (z as f32) < self.hollow[i] && self.top[i] > self.hollow[i]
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
                    // open if any of the 26 round it is air: a voxel bared only across a corner (a slope, a ledge's lip) is
                    // still seen by the tilted camera, and painted as the dark core it showed as dark streaks
                    let open = (-1..=1).any(|c: i32| (-1..=1).any(|b: i32| (-1..=1).any(|a: i32| {
                        (a, b, c) != (0, 0, 0) && (z + c >= 0) && !self.solid(x + a, y + b, z + c)
                    })));
                    if !open {
                        s.set(z, lx, ly, CORE);
                        continue;
                    }
                    // the normal: away from the rock round about
                    let mut nrm = [0f32; 3];
                    // wide across, short up and down: a wall is the same all the way up, so a normal that is noisy from one
                    // column of px to the next lights the wall in thin vertical streaks
                    for dz in -2..=2i32 {
                        for dy in -4..=4i32 {
                            for dx in -4..=4i32 {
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
                        // mostly tipped up or down (strata), only a little sideways: sideways tips read as dark
                        // vertical streaks down the wall, like gaps
                        n = [n[0] + a * 0.22, n[1] + a * 0.14, n[2] + b * 0.6];
                        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                        n = [n[0] / l, n[1] / l, n[2] / l];
                    }
                    let under = self.roofed(x, y, z);
                    let up_face = !self.solid(x, y, z + 1) && n[2] > 0.45;
                    let i = self.at(x, y);
                    // moss grows where a skylight's light falls on the floor
                    let ramp = if up_face && z == 0 && self.sky[i] {
                        &TURF
                    } else if up_face && under {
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
