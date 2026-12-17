//! Shard genesis, stages 1 to 4: from a seed, how a shard settles out of the Void and what land, water and climate
//! it ends up with. Writes out/genesis/<seed>-<stage>.png. Opens no window, uses no GPU.
//!
//!   cargo run --release --example genesis -- 7 42 1001
//!
//! 1. Settling: the seed says where the Void's mana came to rest, as a balance on the five element pairs (each -1..1):
//!    stone(+)/wind(-), water/flame, light/dark, life/death, void/dream.
//! 2. Condensing: land gathers round the anchor stone like a drop, mass conserved: an island in its bubble. Stone
//!    makes it craggy and terraced (mesas), wind low and scoured; void frays the rim and leaves islets adrift.
//! 3. Water: rain (the water axis) falls as droplets that run downhill, cutting and depositing (erosion), then the
//!    flow is traced: streams, lakes where it pools, falls where it pours off the rim into the Void.
//! 4. Climate: per tile warmth, sun on the slope, wind exposure, moisture and soil: the site conditions plants read.

use std::path::Path;

const N: usize = 384;
/// Grains of mana in a shard as it first settles.
#[allow(dead_code)]
const GRAINS: usize = 90_000;
/// Land tiles in a shard as it first settles (crystal growth).
const CELLS: usize = 5_000;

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
    fn s(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
}

fn hash(x: i32, y: i32, s: u64) -> f32 {
    let mut n = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ s.wrapping_mul(0x1656_67B1_9E37_79F9);
    n ^= n >> 29;
    n = n.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    n ^= n >> 32;
    (n >> 40) as f32 / (1u64 << 24) as f32
}

fn vnoise(x: f32, y: f32, s: u64) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash(ix, iy, s) + (hash(ix + 1, iy, s) - hash(ix, iy, s)) * ux;
    let b = hash(ix, iy + 1, s) + (hash(ix + 1, iy + 1, s) - hash(ix, iy + 1, s)) * ux;
    a + (b - a) * uy
}

fn fbm(x: f32, y: f32, s: u64, oct: u32) -> f32 {
    let (mut v, mut amp, mut f, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..oct {
        v += vnoise(x * f, y * f, s + o as u64 * 31) * amp;
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    v / norm
}

/// The five element pairs, each -1..1: [stone/wind, water/flame, light/dark, life/death, void/dream].
struct Balance([f32; 5]);
impl Balance {
    fn stone(&self) -> f32 { self.0[0] }
    fn water(&self) -> f32 { self.0[1] }
    fn light(&self) -> f32 { self.0[2] }
    fn life(&self) -> f32 { self.0[3] }
    fn void(&self) -> f32 { self.0[4] }
}

/// Where the mana came to rest: rolled from the seed, then relaxed toward balance (the Break's scar: a settling that
/// leans hard one way is pulled back a little on the others, since what is spent on one axis is not on the rest).
fn settle(seed: u64) -> Balance {
    let mut r = Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1);
    let mut b = [0f32; 5];
    for v in b.iter_mut() {
        *v = r.s() * r.f().sqrt();
    }
    let total: f32 = b.iter().map(|v| v.abs()).sum();
    if total > 2.2 {
        for v in b.iter_mut() {
            *v *= 2.2 / total;
        }
    }
    Balance(b)
}

struct Shard {
    h: Vec<f32>,       // height above the bubble floor, 0 = Void
    land: Vec<bool>,
    water: Vec<f32>,   // flow accumulation
    lake: Vec<f32>,    // standing water depth
    silt: Vec<f32>,    // deposited sediment
}

fn idx(x: usize, y: usize) -> usize {
    y * N + x
}

/// Land condenses round the anchor stone at the middle. `grown` is how far the land reaches, 1 for what first
/// settled: paying mana for more land raises it (Heph 2026-12-17). Every field here (coastline, relief, lobes) is
/// pinned to fixed places, so more land carries the seed's own character outward and the inland it already had stays
/// as it was; only the old shore, no longer a shore, rises to meet the new land.
#[allow(dead_code)]
fn condense(b: &Balance, seed: u64, grown: f32) -> Shard {
    let mut h = vec![0f32; N * N];
    let c = N as f32 * 0.5;
    let rim = 43.0f32;
    let fray = 0.18 + 0.35 * b.void().max(0.0);
    let relief = 0.35 + 0.55 * (b.stone() * 0.5 + 0.5);
    let scale = 3.0 + 3.0 * (b.stone() * 0.5 + 0.5);
    let mut lr = Rng(seed.wrapping_mul(77) | 1);
    let lobes = (lr.next() % 3) as usize;
    let mut lobe = [(0f32, 0f32, 0f32); 2];
    for l in lobe.iter_mut() {
        let a = lr.f() * std::f32::consts::TAU;
        *l = (a.cos() * 0.75, a.sin() * 0.75, 0.35 + 0.25 * lr.f());
    }
    let rim = rim * if lobes > 0 { 0.8 } else { 1.0 };
    // Sprawl (Heph 2026-12-17): some settlings run out along arms instead of pooling in one drop. Each arm is a
    // wandering path pinned in place from the anchor; land lies within a width of it that depends on its kind:
    // a peninsula tapers to a point, an isthmus pinches thin then swells into a second body, a stretch stays a
    // long narrow ridge. Paying for land extends the arms along their own paths.
    let sprawl = lr.f() < 0.5;
    let arm_count = if sprawl { 1 + (lr.next() % 3) as usize } else { 0 };
    let rim = rim * if sprawl { 0.8 } else { 1.0 };
    let mut arms: Vec<(Vec<(f32, f32)>, u32, f32)> = Vec::new();
    // an arm's path: it turns smoothly (its bend drifts, so it curves and recurves rather than jitters)
    let walk = |lr: &mut Rng, mut px: f32, mut py: f32, mut a: f32, steps: usize, wander: f32| {
        let mut path = vec![(px, py)];
        let mut bend = 0.0f32;
        for _ in 0..steps {
            bend = bend * 0.8 + (lr.f() - 0.5) * wander;
            a += bend;
            px += a.cos() * 0.1;
            py += a.sin() * 0.1;
            path.push((px, py));
        }
        path
    };
    for _ in 0..arm_count {
        let a = lr.f() * std::f32::consts::TAU;
        let wander = 0.3 + 0.5 * lr.f();
        let path = walk(&mut lr, a.cos() * 0.6, a.sin() * 0.6, a, 24, wander);
        let kind = (lr.next() % 3) as u32;
        let w0 = 0.12 + 0.1 * lr.f();
        // forks: a branch or two leaves the arm partway out, a shorter, thinner peninsula of its own
        let forks = (lr.next() % 3) as usize;
        for _ in 0..forks {
            let at = 6 + (lr.next() % 12) as usize;
            let (fx, fy) = path[at];
            let (nx, ny) = path[at + 1];
            let side = if lr.f() < 0.5 { 1.0 } else { -1.0 };
            let fa = (ny - fy).atan2(nx - fx) + side * (0.6 + 0.6 * lr.f());
            let mut branch = path[..=at].to_vec();
            let steps = 6 + (lr.next() % 8) as usize;
            branch.extend(walk(&mut lr, fx, fy, fa, steps, wander).into_iter().skip(1));
            arms.push((branch, 0, w0 * 0.7));
        }
        arms.push((path, kind, w0));
    }
    // how far along its path (0..1) each arm reaches for the land paid for so far
    let reach = (0.6 * grown).min(1.0);
    // a sprawling settling spends paid land mostly along its arms; its body swells slowly
    let grown = if sprawl { 1.0 + (grown - 1.0) * 0.35 } else { grown };
    let arm_ratio = |dx: f32, dy: f32| -> (f32, f32) {
        // (distance / width: below 1 is land, how high its spine is there)
        let mut best = (f32::MAX, 0.0);
        for (path, kind, w0) in &arms {
            let segs = ((path.len() - 1) as f32 * reach) as usize;
            for k in 0..segs {
                let (ax, ay) = path[k];
                let (bx, by) = path[k + 1];
                let (ex, ey) = (bx - ax, by - ay);
                let t = (((dx - ax) * ex + (dy - ay) * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
                let d = ((dx - ax - ex * t).powi(2) + (dy - ay - ey * t).powi(2)).sqrt();
                let u = (k as f32 + t) / (path.len() - 1) as f32 / reach.max(0.01); // 0 at the root, 1 at the tip
                let w = match kind {
                    0 => w0 * 1.6 * (1.0 - u).max(0.0).powf(0.7) + 0.02,
                    1 => {
                        if u < 0.65 {
                            w0 * (1.0 - 0.6 * (u / 0.65)).max(0.35)
                        } else {
                            w0 * (0.4 + 3.0 * ((u - 0.65) / 0.35).min(1.0).sqrt() * (1.0 - ((u - 0.9) / 0.1).max(0.0)))
                        }
                    }
                    _ => w0 * 0.8,
                };
                // bulges and narrows along the arm, its own pattern for each arm
                let w = w * (0.55 + 0.9 * fbm(u * 5.0 * reach + *w0 * 40.0, *w0 * 17.0, seed + 21, 3));
                let q = d / w.max(0.01);
                if q < best.0 {
                    best = (q, (1.0 - q).max(0.0).sqrt() * (0.7 - 0.3 * u));
                }
            }
        }
        best
    };
    for y in 0..N {
        for x in 0..N {
            let (dx, dy) = ((x as f32 - c) / rim, (y as f32 - c) / rim);
            // a warped radius: the rim's coastline
            let ang = dy.atan2(dx);
            let warp = fbm(ang.cos() * 1.6 + 7.0, ang.sin() * 1.6 + 7.0, seed + 1, 4) - 0.5;
            let r = (dx * dx + dy * dy).sqrt() * (1.0 - warp * fray * 1.6) + (fbm(x as f32 / 18.0, y as f32 / 18.0, seed + 2, 3) - 0.5) * fray;
            let in_lobe = (0..lobes).any(|k| {
                let (lx, ly, lr) = lobe[k];
                ((dx - lx).powi(2) + (dy - ly).powi(2)).sqrt() < lr * (1.0 - warp * fray)
            });
            // the arms' coasts are warped (two scales of noise push the point about) so they wind and notch
            let (wx, wy) = (fbm(x as f32 / 22.0, y as f32 / 22.0, seed + 31, 3) - 0.5, fbm(x as f32 / 22.0, y as f32 / 22.0, seed + 37, 3) - 0.5);
            let (vx, vy) = (fbm(x as f32 / 7.0, y as f32 / 7.0, seed + 41, 2) - 0.5, fbm(x as f32 / 7.0, y as f32 / 7.0, seed + 43, 2) - 0.5);
            let (ar, spine) = if arms.is_empty() { (f32::MAX, 0.0) } else { arm_ratio(dx + wx * 0.45 + vx * 0.12, dy + wy * 0.45 + vy * 0.12) };
            // body and arms melt into each other (a smooth union), so an arm leaves the body in a broad shoulder
            let (fb, fa) = (grown - r, (1.0 - ar.min(4.0)) * 0.35);
            let k = 0.18;
            let hk = (0.5 + 0.5 * (fb - fa) / k).clamp(0.0, 1.0);
            let union = fa + (fb - fa) * hk + k * hk * (1.0 - hk);
            if union <= 0.0 && !in_lobe {
                continue;
            }
            // a drop: high in the middle, falling to the rim; then relief on top. Some seeds settle as two or three
            // lobes round the anchor (metaballs), so shards differ in shape, not only in coastline
            // the profile is fixed (it never goes below zero however far the land reaches); only a band along the
            // present shore slopes down to the rim
            let shore = |d: f32| {
                let t = (d / 0.22).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            let mut dome = (1.0 / (1.0 + 1.3 * r * r)) * shore(grown - r);
            if fa > fb.min(0.0) {
                dome = dome.max(spine.max(0.25) * shore(union));
            }
            for k in 0..lobes {
                let (lx, ly, lr) = lobe[k];
                let (ex, ey) = (dx - lx, dy - ly);
                let q = (ex * ex + ey * ey).sqrt() / lr;
                if q < 1.0 {
                    dome = dome.max((1.0 - q * q).powf(0.8) * 0.75);
                }
            }
            let n = fbm(x as f32 / N as f32 * scale, y as f32 / N as f32 * scale, seed + 3, 5);
            // ridged noise on stone shards: crags
            let ridge = 1.0 - (n * 2.0 - 1.0).abs();
            let rough = if b.stone() > 0.0 { n * (1.0 - b.stone()) + ridge * b.stone() } else { n };
            let mut v = dome * (0.45 + relief * rough);
            // wind scours: lower, smoother
            if b.stone() < 0.0 {
                v *= 1.0 + 0.5 * b.stone();
            }
            // stone terraces into mesas
            if b.stone() > 0.3 {
                let steps = 6.0;
                let q = (v * steps).floor() / steps;
                let t = ((v * steps).fract() - 0.75).max(0.0) * 4.0;
                v = q + t / steps;
            }
            h[idx(x, y)] = v.max(0.02);
        }
    }
    // void frays the rim and leaves islets adrift
    if b.void() > 0.2 {
        for y in 0..N {
            for x in 0..N {
                let i = idx(x, y);
                if h[i] == 0.0 && hash(x as i32 / 7, y as i32 / 7, seed + 9) < b.void() * 0.06 {
                    let (dx, dy) = ((x as f32 - c) / rim, (y as f32 - c) / rim);
                    if dx * dx + dy * dy < (grown + 0.4).powi(2) {
                        h[i] = 0.1 + 0.2 * fbm(x as f32 / 4.0, y as f32 / 4.0, seed + 10, 2);
                    }
                }
            }
        }
    }
    let land = h.iter().map(|v| *v > 0.0).collect();
    Shard { h, land, water: vec![0.0; N * N], lake: vec![0.0; N * N], silt: vec![0.0; N * N] }
}

/// Land by particle deposition (Heph 2026-12-17): the Void's mana settles grain by grain. Each grain is dropped at
/// the current BUDDING POINT and rolls like sand to a lower neighbour while the drop there is steeper than the angle
/// of repose, then rests and raises that tile by one. The seed runs a single stream that says where budding goes
/// next: the bud wanders with a smoothly turning heading, sometimes falls back to an earlier bud (mass gathers),
/// sometimes forks (a new arm starts from an old bud). `grains` is the land paid for: more grains continue the
/// same stream from where it stopped, so the land already there only ever gains and keeps its character.
///   stone: steeper repose (crags, mesas); wind: shallow repose (low plains)
///   void: buds leap more, leaving islets; sprawl (rolled): how far a bud strays from what is already there
#[allow(dead_code)]
fn deposit(b: &Balance, seed: u64, grains: usize) -> Shard {
    let mut count = vec![0i32; N * N];
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9) | 1);
    let c = N as f32 * 0.5;
    let sprawl = r.f().powf(1.5); // 0 a tight drop .. 1 a wandering archipelago-in-one
    let repose = 0.6 + 1.6 * (b.stone() * 0.5 + 0.5); // grains of drop a grain will still roll down
    let step = 1.5 + 3.5 * sprawl; // px a bud moves per batch
    let leap = 0.02 + 0.06 * b.void().max(0.0);
    let fork = 0.01 + 0.05 * sprawl;
    let back = 0.03 + 0.12 * (1.0 - sprawl);
    let mut buds: Vec<(f32, f32)> = vec![(c, c)];
    let (mut bx, mut by, mut heading, mut turn) = (c, c, r.f() * std::f32::consts::TAU, 0.0f32);
    let batch = 160;
    let order = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)];
    let mut dropped = 0;
    while dropped < grains {
        // where budding goes next
        let roll = r.f();
        if dropped < grains.min(4000) {
            // the anchor's own first mass
        } else if roll < back {
            let k = (r.next() % buds.len() as u64) as usize;
            (bx, by) = buds[k];
            heading = r.f() * std::f32::consts::TAU;
        } else if roll < back + fork {
            let k = (r.next() % buds.len() as u64) as usize;
            (bx, by) = buds[k];
            heading = (by - c).atan2(bx - c) + (r.f() - 0.5) * 2.0;
        } else if roll < back + fork + leap {
            bx += heading.cos() * step * 8.0;
            by += heading.sin() * step * 8.0;
        } else {
            turn = turn * 0.85 + (r.f() - 0.5) * 0.5;
            heading += turn;
            // a gentle pull back toward the anchor, so arms curl rather than run off for ever
            let out = ((bx - c).powi(2) + (by - c).powi(2)).sqrt() / (N as f32 * 0.42);
            let home = (c - by).atan2(c - bx);
            let pull = out.powi(3) * 0.4;
            heading = heading + (((home - heading).sin()).atan2((home - heading).cos())) * pull;
            bx += heading.cos() * step;
            by += heading.sin() * step;
        }
        bx = bx.clamp(12.0, N as f32 - 13.0);
        by = by.clamp(12.0, N as f32 - 13.0);
        buds.push((bx, by));
        for _ in 0..batch {
            // a little spread round the bud
            let a = r.f() * std::f32::consts::TAU;
            let d = r.f().sqrt() * 5.0;
            let (mut x, mut y) = ((bx + a.cos() * d) as i32, (by + a.sin() * d) as i32);
            for _ in 0..400 {
                let here = count[idx(x as usize, y as usize)];
                let start = (r.next() % 8) as usize;
                let mut moved = false;
                for k in 0..8 {
                    let (ox, oy) = order[(start + k) % 8];
                    let (nx, ny) = (x + ox, y + oy);
                    if nx < 2 || ny < 2 || nx >= N as i32 - 2 || ny >= N as i32 - 2 {
                        continue;
                    }
                    // the ground is not uniform sand: some places hold a steeper face (sticky noise), and each
                    // grain's own footing varies, so slopes come out rough, never a clean cone
                    let diag = if ox != 0 && oy != 0 { 0.41 } else { 0.0 };
                    let sticky = 1.6 * (vnoise(nx as f32 / 9.0, ny as f32 / 9.0, seed + 51) - 0.35).max(0.0);
                    let need = (repose + sticky) * (1.0 + diag) + r.f() * 0.8;
                    if (here - count[idx(nx as usize, ny as usize)]) as f32 > need {
                        x = nx;
                        y = ny;
                        moved = true;
                        break;
                    }
                }
                if !moved {
                    break;
                }
            }
            count[idx(x as usize, y as usize)] += 1;
        }
        dropped += batch;
    }
    // grains to height, with a little relief noise so slopes are not perfectly conical
    let mut h = vec![0f32; N * N];
    let top = *count.iter().max().unwrap_or(&1) as f32;
    let scale = (0.8 + 0.4 * (b.stone() * 0.5 + 0.5)) / top.max(1.0) * (top / 40.0).min(1.0).max(0.5);
    for y in 0..N {
        for x in 0..N {
            let i = idx(x, y);
            if count[i] > 0 {
                let n = fbm(x as f32 / 14.0, y as f32 / 14.0, seed + 3, 4);
                let mut v = count[i] as f32 * scale * (0.8 + 0.4 * n);
                if b.stone() > 0.3 {
                    let steps = 7.0;
                    let q = (v * steps).floor() / steps;
                    let t = ((v * steps).fract() - 0.75).max(0.0) * 4.0;
                    v = q + t / steps;
                }
                h[i] = v.max(0.02);
            }
        }
    }
    let land = h.iter().map(|v| *v > 0.0).collect();
    Shard { h, land, water: vec![0.0; N * N], lake: vec![0.0; N * N], silt: vec![0.0; N * N] }
}

/// Land by crystal growth on the coastline (Heph 2026-12-17). The coast is known at every step: the sea cells
/// touching land. Each one has an attachment rate, and the next cell to join is the one whose (seeded, exponential)
/// waiting time runs out first: kinetic Monte Carlo, as for a growing crystal. The rate is
///   rate = (land neighbours + 1)^smooth           positive: fills coves (compact); negative: tips race (dendrites)
///        x exp(field x pull)                       the seed's own growth field: where its coast wants to go
///        x (1 + aniso x cos(fold x (facing - axis)))  crystal axes: preferred directions the coast grows along
/// Stone gives more anisotropy and six-fold axes (crystalline coasts), wind two-fold (long shards along one axis),
/// void now and then starts a new nucleus off the coast (islets). Paying for land pops more cells from the same
/// queue; land already there never changes. Height is the land's age (the first crystal is the highland) roughened.
fn crystal(b: &Balance, seed: u64, cells: usize) -> Shard {
    use std::cmp::Ordering;
    use std::collections::BinaryHeap;
    #[derive(PartialEq)]
    struct T(f32, usize, u32);
    impl Eq for T {}
    impl PartialOrd for T {
        fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
            Some(self.cmp(o))
        }
    }
    impl Ord for T {
        fn cmp(&self, o: &Self) -> Ordering {
            o.0.total_cmp(&self.0)
        }
    }
    let mut r = Rng(seed.wrapping_mul(0x5851_F42D_4C95_7F2D) | 1);
    // the seed's growth character
    let smooth = 2.4 - 3.4 * r.f().powf(0.8); // 2.4 compact .. -1.0 dendritic
    let pull = 1.5 + 3.5 * r.f();
    let stone = b.stone();
    let (fold, aniso) = if stone > 0.15 { (6.0, 0.25 + 0.6 * stone) } else if stone < -0.15 { (2.0, 0.3 + 0.7 * -stone) } else { (4.0, 0.15) };
    let axis = r.f() * std::f32::consts::TAU;
    let nucleate = 0.0004 * b.void().max(0.0);
    let field_scale = 18.0 + 30.0 * r.f();
    let mut land = vec![false; N * N];
    let mut age = vec![0u32; N * N];
    let mut ver = vec![0u32; N * N];
    let mut q = BinaryHeap::new();
    let c = N / 2;
    let rate = |land: &Vec<bool>, x: usize, y: usize| -> f32 {
        // land touching across a face holds a new cell better than land touching at a corner
        let (mut n, mut sx, mut sy) = (0.0f32, 0.0f32, 0.0f32);
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if (dx, dy) != (0, 0) && land[idx((x as i32 + dx) as usize, (y as i32 + dy) as usize)] {
                    let w = if dx == 0 || dy == 0 { 1.0 } else { 0.5 };
                    n += w;
                    sx += dx as f32;
                    sy += dy as f32;
                }
            }
        }
        // the coast faces away from its land neighbours
        let facing = (-sy).atan2(-sx);
        // anchor-relative, so the shape never depends on the size of the map it is drawn on
        let f = fbm((x as f32 - (N / 2) as f32) / field_scale + 500.0, (y as f32 - (N / 2) as f32) / field_scale + 500.0, seed + 61, 4) - 0.5;
        (n + 1.0).powf(smooth) * (f * pull * 2.0).exp() * (1.0 + aniso * (fold * (facing - axis)).cos()).max(0.05)
    };
    let push = |q: &mut BinaryHeap<T>, ver: &mut Vec<u32>, land: &Vec<bool>, now: f32, x: usize, y: usize| {
        if x < 3 || y < 3 || x >= N - 3 || y >= N - 3 || land[idx(x, y)] {
            return;
        }
        let i = idx(x, y);
        ver[i] += 1;
        let u = hash(x as i32, y as i32, seed.wrapping_add(ver[i] as u64 * 7919)).max(1e-6);
        q.push(T(now - u.ln() / rate(land, x, y), i, ver[i]));
    };
    let mut grown = 0;
    let mut now = 0.0f32;
    let add = |q: &mut BinaryHeap<T>, ver: &mut Vec<u32>, land: &mut Vec<bool>, age: &mut Vec<u32>, now: f32, i: usize, grown: &mut usize| {
        land[i] = true;
        age[i] = *grown as u32;
        *grown += 1;
        let (x, y) = (i % N, i / N);
        // the coast is the sea cells sharing a face with land (so growth never leaks through corners)
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            push(q, ver, land, now, (x as i32 + dx) as usize, (y as i32 + dy) as usize);
        }
        // corner cells' rates changed too, if they are already on the coast
        for (dx, dy) in [(1i32, 1i32), (-1, -1), (1, -1), (-1, 1)] {
            let (nx, ny) = ((x as i32 + dx) as usize, (y as i32 + dy) as usize);
            let on_coast = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| land[idx((nx as i32 + a) as usize, (ny as i32 + b) as usize)]);
            if on_coast {
                push(q, ver, land, now, nx, ny);
            }
        }
    };
    add(&mut q, &mut ver, &mut land, &mut age, 0.0, idx(c, c), &mut grown);
    while grown < cells {
        let Some(T(t, i, v)) = q.pop() else { break };
        if v != ver[i] || land[i] {
            continue;
        }
        now = t;
        add(&mut q, &mut ver, &mut land, &mut age, now, i, &mut grown);
        // void: a new nucleus somewhere off the coast
        if r.f() < nucleate {
            let (x, y) = (i % N, i / N);
            let a = r.f() * std::f32::consts::TAU;
            let d = 8.0 + 20.0 * r.f();
            let (nx, ny) = ((x as f32 + a.cos() * d) as usize, (y as f32 + a.sin() * d) as usize);
            if nx > 4 && ny > 4 && nx < N - 4 && ny < N - 4 && !land[idx(nx, ny)] {
                add(&mut q, &mut ver, &mut land, &mut age, now, idx(nx, ny), &mut grown);
            }
        }
    }
    // pinholes close: sea almost surrounded by land fills in (only ever adds land)
    for _ in 0..2 {
        let before = land.clone();
        for y in 1..N - 1 {
            for x in 1..N - 1 {
                let i = idx(x, y);
                if before[i] {
                    continue;
                }
                let faces = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)].iter().filter(|(a, b)| before[idx((x as i32 + a) as usize, (y as i32 + b) as usize)]).count();
                if faces >= 3 {
                    land[i] = true;
                    age[i] = grown as u32;
                }
            }
        }
    }
    // height: older land stands higher (the first crystal is the highland), plus relief; the coast drops to the rim
    let mut h = vec![0f32; N * N];
    let dist = coast_distance(&land);
    let relief = 0.35 + 0.5 * (stone * 0.5 + 0.5);
    for i in 0..N * N {
        if land[i] {
            let (x, y) = (i % N, i / N);
            let old = 1.0 - age[i] as f32 / grown.max(1) as f32;
            let n = fbm(x as f32 / 16.0, y as f32 / 16.0, seed + 3, 5);
            let ridge = 1.0 - (n * 2.0 - 1.0).abs();
            let rough = if stone > 0.0 { n * (1.0 - stone) + ridge * stone } else { n };
            let shore = (dist[i] as f32 / 6.0).min(1.0);
            let mut v = (0.15 + 0.55 * old.powf(1.5) + relief * rough * 0.6) * (0.3 + 0.7 * shore);
            if stone > 0.3 {
                let steps = 7.0;
                let qv = (v * steps).floor() / steps;
                let t = ((v * steps).fract() - 0.75).max(0.0) * 4.0;
                v = qv + t / steps;
            }
            h[i] = v.max(0.02);
        }
    }
    let _ = now;
    Shard { h, land, water: vec![0.0; N * N], lake: vec![0.0; N * N], silt: vec![0.0; N * N] }
}

/// Steps from each land tile to the nearest sea (8-neighbour breadth first).
fn coast_distance(land: &[bool]) -> Vec<u32> {
    let mut d = vec![u32::MAX; N * N];
    let mut q = std::collections::VecDeque::new();
    for i in 0..N * N {
        if !land[i] {
            d[i] = 0;
            q.push_back(i);
        }
    }
    while let Some(i) = q.pop_front() {
        let (x, y) = ((i % N) as i32, (i / N) as i32);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= N as i32 || ny >= N as i32 {
                    continue;
                }
                let j = idx(nx as usize, ny as usize);
                if d[j] == u32::MAX {
                    d[j] = d[i] + 1;
                    q.push_back(j);
                }
            }
        }
    }
    d
}

fn grad(h: &[f32], land: &[bool], x: f32, y: f32) -> (f32, f32, f32) {
    let (ix, iy) = (x.floor() as usize, y.floor() as usize);
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let g = |x: usize, y: usize| if land[idx(x, y)] { h[idx(x, y)] } else { -0.3 };
    let (a, b, c, d) = (g(ix, iy), g(ix + 1, iy), g(ix, iy + 1), g(ix + 1, iy + 1));
    let gx = (b - a) * (1.0 - fy) + (d - c) * fy;
    let gy = (c - a) * (1.0 - fx) + (d - b) * fx;
    let height = a * (1.0 - fx) * (1.0 - fy) + b * fx * (1.0 - fy) + c * (1.0 - fx) * fy + d * fx * fy;
    (gx, gy, height)
}

/// Droplet erosion (after Beyer 2015, "Implementation of a method for hydraulic erosion"): each raindrop runs
/// downhill with a little inertia, carrying sediment up to a capacity set by its speed, water and the slope. It
/// erodes over a small brush where it can carry more, deposits (bilinearly) where it slows or climbs, and
/// evaporates as it goes. Drops that run off the rim fall into the Void with their load.
fn erode(s: &mut Shard, b: &Balance, seed: u64) {
    const HS: f32 = 60.0; // heights in cells while eroding
    for v in s.h.iter_mut() {
        *v *= HS;
    }
    let drops = (20000.0 + 60000.0 * (b.water() * 0.5 + 0.5)) as usize;
    let mut r = Rng(seed ^ 0xDEAD_BEEF);
    let (inertia, cap_k, min_slope, dep, ero, evap, grav) = (0.05f32, 4.0f32, 0.01f32, 0.3f32, 0.3f32, 0.02f32, 4.0f32);
    let mut brush = Vec::new();
    let mut wsum = 0.0;
    for dy in -2i32..=2 {
        for dx in -2i32..=2 {
            let d = ((dx * dx + dy * dy) as f32).sqrt();
            if d < 2.5 {
                brush.push((dx, dy, 2.5 - d));
                wsum += 2.5 - d;
            }
        }
    }
    for b in brush.iter_mut() {
        b.2 /= wsum;
    }
    for _ in 0..drops {
        let (mut x, mut y) = (3.0 + r.f() * (N - 7) as f32, 3.0 + r.f() * (N - 7) as f32);
        if !s.land[idx(x as usize, y as usize)] {
            continue;
        }
        let (mut dx, mut dy, mut speed, mut water, mut load) = (0.0f32, 0.0f32, 1.0f32, 1.0f32, 0.0f32);
        for _ in 0..40 {
            let (ix, iy) = (x as usize, y as usize);
            let (fx, fy) = (x - ix as f32, y - iy as f32);
            let (gx, gy, h0) = grad(&s.h, &s.land, x, y);
            dx = dx * inertia - gx * (1.0 - inertia);
            dy = dy * inertia - gy * (1.0 - inertia);
            let l = (dx * dx + dy * dy).sqrt();
            if l < 1e-6 {
                break;
            }
            dx /= l;
            dy /= l;
            let (nx, ny) = (x + dx, y + dy);
            if nx < 3.0 || ny < 3.0 || nx >= (N - 4) as f32 || ny >= (N - 4) as f32 {
                break;
            }
            s.water[idx(ix, iy)] += water;
            if !s.land[idx(nx as usize, ny as usize)] {
                break;
            }
            let (_, _, h1) = grad(&s.h, &s.land, nx, ny);
            let dh = h1 - h0;
            let cap = (-dh).max(min_slope) * speed * water * cap_k;
            if load > cap || dh > 0.0 {
                let amount = if dh > 0.0 { load.min(dh) } else { (load - cap) * dep };
                load -= amount;
                for (cx, cy, w) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
                    let k = idx(ix + cx, iy + cy);
                    if s.land[k] {
                        s.h[k] += amount * w;
                        s.silt[k] += amount * w;
                    }
                }
            } else {
                let amount = ((cap - load) * ero).min(-dh);
                for (bx, by, w) in &brush {
                    let k = idx((ix as i32 + bx) as usize, (iy as i32 + by) as usize);
                    if s.land[k] {
                        let take = (amount * w).min(s.h[k] - 0.3).max(0.0);
                        s.h[k] -= take;
                        load += take;
                    }
                }
            }
            speed = (speed * speed + dh * grav).max(0.0).sqrt();
            water *= 1.0 - evap;
            x = nx;
            y = ny;
        }
    }
    for v in s.h.iter_mut() {
        *v /= HS;
    }
    for v in s.silt.iter_mut() {
        *v /= HS;
    }
}

/// Lakes: fill every hollow up to its spill point (priority flood). What it filled is standing water.
fn lakes(s: &mut Shard) {
    use std::cmp::Ordering;
    use std::collections::BinaryHeap;
    #[derive(PartialEq)]
    struct C(f32, usize);
    impl Eq for C {}
    impl PartialOrd for C {
        fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
            Some(self.cmp(o))
        }
    }
    impl Ord for C {
        fn cmp(&self, o: &Self) -> Ordering {
            o.0.total_cmp(&self.0)
        }
    }
    let mut filled = s.h.clone();
    let mut done = vec![false; N * N];
    let mut q = BinaryHeap::new();
    for y in 0..N {
        for x in 0..N {
            let i = idx(x, y);
            let edge = x == 0 || y == 0 || x == N - 1 || y == N - 1 || [(0i32, 1i32), (1, 0), (0, -1), (-1, 0)].iter().any(|(a, b)| !s.land[idx((x as i32 + a) as usize, (y as i32 + b) as usize)]);
            if s.land[i] && edge {
                q.push(C(filled[i], i));
                done[i] = true;
            }
        }
    }
    while let Some(C(h, i)) = q.pop() {
        let (x, y) = (i % N, i / N);
        for (a, b) in [(0i32, 1i32), (1, 0), (0, -1), (-1, 0)] {
            let (nx, ny) = (x as i32 + a, y as i32 + b);
            if nx < 0 || ny < 0 || nx >= N as i32 || ny >= N as i32 {
                continue;
            }
            let j = idx(nx as usize, ny as usize);
            if done[j] || !s.land[j] {
                continue;
            }
            done[j] = true;
            filled[j] = filled[j].max(h + 1e-4);
            q.push(C(filled[j], j));
        }
    }
    // only hollows that collect enough flow hold water; the rest dry out
    for i in 0..N * N {
        let d = filled[i] - s.h[i];
        if d > 0.006 {
            s.lake[i] = d;
        }
    }
    // puddles are not lakes: drop standing water bodies under a dozen cells
    let mut seen = vec![false; N * N];
    for i in 0..N * N {
        if s.lake[i] == 0.0 || seen[i] {
            continue;
        }
        let mut body = vec![i];
        seen[i] = true;
        let mut k = 0;
        while k < body.len() {
            let j = body[k];
            k += 1;
            let (x, y) = ((j % N) as i32, (j / N) as i32);
            for (a, b) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + a, y + b);
                if nx < 0 || ny < 0 || nx >= N as i32 || ny >= N as i32 {
                    continue;
                }
                let n = idx(nx as usize, ny as usize);
                if s.lake[n] > 0.0 && !seen[n] {
                    seen[n] = true;
                    body.push(n);
                }
            }
        }
        if body.len() < 12 {
            for j in body {
                s.lake[j] = 0.0;
            }
        }
    }
}

struct Climate {
    warm: Vec<f32>,
    sun: Vec<f32>,
    wind: Vec<f32>,
    wet: Vec<f32>,
    soil: Vec<f32>,
}

fn blur(v: &[f32], r: i32) -> Vec<f32> {
    let mut out = vec![0f32; N * N];
    for y in 0..N as i32 {
        for x in 0..N as i32 {
            let (mut s, mut n) = (0.0, 0.0);
            for dy in -r..=r {
                for dx in -r..=r {
                    let (xx, yy) = (x + dx, y + dy);
                    if xx >= 0 && yy >= 0 && xx < N as i32 && yy < N as i32 {
                        s += v[idx(xx as usize, yy as usize)];
                        n += 1.0;
                    }
                }
            }
            out[idx(x as usize, y as usize)] = s / n;
        }
    }
    out
}

fn climate(s: &Shard, b: &Balance) -> Climate {
    let mut c = Climate { warm: vec![0.0; N * N], sun: vec![0.0; N * N], wind: vec![0.0; N * N], wet: vec![0.0; N * N], soil: vec![0.0; N * N] };
    let near_water: Vec<f32> = (0..N * N).map(|i| if s.lake[i] > 0.0 || s.water[i] > 40.0 { 1.0 } else { 0.0 }).collect();
    let near_water = blur(&blur(&near_water, 3), 3);
    let mean = blur(&s.h, 6);
    let sun_dir = [-0.5f32, -0.6, 0.62]; // the painters' light, upper left
    for y in 1..N - 1 {
        for x in 1..N - 1 {
            let i = idx(x, y);
            if !s.land[i] {
                continue;
            }
            let gx = (s.h[idx(x + 1, y)] - s.h[idx(x - 1, y)]) * RELIEF * 0.5;
            let gy = (s.h[idx(x, y + 1)] - s.h[idx(x, y - 1)]) * RELIEF * 0.5;
            let l = (gx * gx + gy * gy + 1.0).sqrt();
            let n = [-gx / l, -gy / l, 1.0 / l];
            let slope = 1.0 - n[2];
            c.warm[i] = (0.55 - 0.35 * b.water() * 0.3 - 0.35 * (-b.water()).min(0.0) + 0.3 * (-b.water()).max(0.0) - s.h[i] * 0.55).clamp(0.0, 1.0);
            let facing = n[0] * sun_dir[0] + n[1] * sun_dir[1] + n[2] * sun_dir[2];
            c.sun[i] = (0.5 + 0.3 * b.light() + 0.5 * (facing - 0.6)).clamp(0.0, 1.0);
            let exposed = (s.h[i] - mean[i]) * 5.0 + (s.h[i] - 0.6) * 0.4;
            c.wind[i] = (0.3 - 0.15 * b.stone() + exposed).clamp(0.0, 1.0);
            let flow = (s.water[i].max(1.0).ln() / 8.0).min(1.0);
            c.wet[i] = (0.3 + 0.35 * b.water() + 0.4 * near_water[i] + 0.3 * flow - 0.25 * c.wind[i]).clamp(0.0, 1.0);
            c.soil[i] = ((1.0 - slope * 2.0).max(0.0) * (0.35 + 0.3 * b.life()) + s.silt[i] * 25.0).clamp(0.0, 1.0);
        }
    }
    c
}

/// Cells of height a height of 1.0 stands for (for slopes and shadows).
const RELIEF: f32 = 40.0;

/// Stage 1, light: before there is land, a settling has a sky. Its light/dark lean sets how strong and how high its
/// sun stands (and so how long its shadows are); the sun's bearing comes from the seed.
struct Sky {
    dir: [f32; 3],
    strength: f32,
}

fn sky(b: &Balance, seed: u64) -> Sky {
    let mut r = Rng(seed.wrapping_mul(0x1234_5677) | 1);
    let elev = (32.0 + 22.0 * b.light() + (r.f() - 0.5) * 10.0).to_radians();
    let bearing = r.f() * std::f32::consts::TAU;
    Sky { dir: [bearing.cos() * elev.cos(), bearing.sin() * elev.cos(), elev.sin()], strength: (0.75 + 0.25 * b.light()).clamp(0.4, 1.0) }
}

/// Light on the land: Lambert on each slope times a cast shadow (a ray marched toward the sun over the heights).
fn sunlight(s: &Shard, sky: &Sky) -> Vec<f32> {
    let mut out = vec![0f32; N * N];
    let flat = (sky.dir[0] * sky.dir[0] + sky.dir[1] * sky.dir[1]).sqrt().max(1e-3);
    let (sx, sy) = (sky.dir[0] / flat, sky.dir[1] / flat);
    let rise = sky.dir[2] / flat; // height gained per cell walked toward the sun
    for y in 1..N - 1 {
        for x in 1..N - 1 {
            let i = idx(x, y);
            if !s.land[i] {
                continue;
            }
            let gx = (s.h[idx(x + 1, y)] - s.h[idx(x - 1, y)]) * RELIEF * 0.5;
            let gy = (s.h[idx(x, y + 1)] - s.h[idx(x, y - 1)]) * RELIEF * 0.5;
            let l = (gx * gx + gy * gy + 1.0).sqrt();
            let lambert = ((-gx * sky.dir[0] - gy * sky.dir[1] + sky.dir[2]) / l).max(0.0);
            let mut lit = 1.0;
            let (mut px, mut py, mut ph) = (x as f32 + 0.5, y as f32 + 0.5, s.h[i] * RELIEF);
            for _ in 0..90 {
                px += sx;
                py += sy;
                ph += rise;
                if px < 0.0 || py < 0.0 || px >= N as f32 || py >= N as f32 || ph > RELIEF * 1.6 {
                    break;
                }
                let j = idx(px as usize, py as usize);
                if s.land[j] && s.h[j] * RELIEF > ph {
                    lit = 0.35;
                    break;
                }
            }
            out[i] = (lambert * lit * sky.strength).clamp(0.0, 1.0);
        }
    }
    out
}

/// Stage 4, vegetation: succession, fast-forwarded a year at a time. Each tile climbs the seral ladder
///   bare rock -> moss and lichen -> grass and herbs -> shrubs -> woodland
/// as fast as its site lets it (soil, moisture, warmth, sun, the life/death lean) and no higher than its site can
/// hold (wind-scoured ridges stay grass, thin dry soil stays scrub). Moss builds soil as it goes. Trees and shrubs
/// do not appear from nowhere: they need a neighbour within reach already at that stage, so woods spread out from
/// where the seed first sent them, in fronts. Which trees: willow by water, conifer where cold or exposed or poor,
/// broadleaf elsewhere.
#[derive(Clone, Copy, PartialEq)]
enum Tree {
    None,
    Broadleaf,
    Conifer,
    Willow,
}

struct Growth {
    stage: Vec<u8>,
    tree: Vec<Tree>,
    soil: Vec<f32>,
}

fn succession(s: &Shard, c: &Climate, b: &Balance, seed: u64, years: u32) -> Growth {
    let mut r = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407) | 1);
    let mut g = Growth { stage: vec![0; N * N], tree: vec![Tree::None; N * N], soil: c.soil.clone() };
    let life = b.life() * 0.5 + 0.5;
    // the site's ceiling and its pace
    let ceiling = |i: usize, soil: f32| -> u8 {
        if s.lake[i] > 0.0 {
            return 0;
        }
        let mut top = 4u8;
        if c.wind[i] > 0.7 {
            top = 2;
        } else if c.wind[i] > 0.55 {
            top = 3;
        }
        if soil < 0.12 {
            top = top.min(1);
        } else if soil < 0.3 || c.wet[i] < 0.25 {
            top = top.min(3);
        }
        top
    };
    let pace = |i: usize, soil: f32| -> f32 {
        let warm = 1.0 - (c.warm[i] - 0.55).abs() * 1.6;
        (0.08 + 0.5 * soil) * (0.3 + 0.7 * c.wet[i]) * (0.4 + 0.6 * warm.max(0.0)) * (0.5 + 0.5 * c.sun[i]) * (0.5 + life)
    };
    // first arrivals of woody plants: a few seeded spots
    let land_tiles: Vec<usize> = (0..N * N).filter(|i| s.land[*i] && s.lake[*i] == 0.0).collect();
    let mut founders = Vec::new();
    for _ in 0..(8.0 + 24.0 * life) as usize {
        if !land_tiles.is_empty() {
            founders.push(land_tiles[(r.next() % land_tiles.len() as u64) as usize]);
        }
    }
    let founders: std::collections::HashSet<usize> = founders.into_iter().collect();
    for _ in 0..years {
        let prev = g.stage.clone();
        for y in 2..N - 2 {
            for x in 2..N - 2 {
                let i = idx(x, y);
                if !s.land[i] {
                    continue;
                }
                let st = prev[i];
                if st >= ceiling(i, g.soil[i]) {
                    continue;
                }
                // woody stages need a neighbour already there (seed rain from within 2 tiles), or a founder
                if st >= 2 {
                    let mut near = founders.contains(&i);
                    'look: for dy in -2i32..=2 {
                        for dx in -2i32..=2 {
                            if prev[idx((x as i32 + dx) as usize, (y as i32 + dy) as usize)] > st {
                                near = true;
                                break 'look;
                            }
                        }
                    }
                    if !near {
                        continue;
                    }
                }
                if r.f() < pace(i, g.soil[i]) {
                    g.stage[i] = st + 1;
                    if st + 1 == 1 {
                        g.soil[i] = (g.soil[i] + 0.04).min(1.0);
                    }
                }
            }
        }
        // cover builds soil
        for i in 0..N * N {
            if g.stage[i] >= 1 {
                g.soil[i] = (g.soil[i] + 0.004 * g.stage[i] as f32).min(1.0);
            }
        }
    }
    if std::env::var("GENESIS_DEBUG").is_ok() {
        let mut hist = [0usize; 5];
        let mut caps = [0usize; 5];
        for i in 0..N * N {
            if s.land[i] {
                hist[g.stage[i] as usize] += 1;
                caps[ceiling(i, g.soil[i]) as usize] += 1;
            }
        }
        eprintln!("years {years}: stages {hist:?}, ceilings {caps:?}");
    }
    // which trees
    for i in 0..N * N {
        if g.stage[i] >= 3 {
            let water_near = c.wet[i] > 0.72;
            g.tree[i] = if water_near {
                Tree::Willow
            } else if c.warm[i] < 0.32 || c.wind[i] > 0.5 || g.soil[i] < 0.35 {
                Tree::Conifer
            } else {
                Tree::Broadleaf
            };
        }
    }
    g
}

/// The shard as a JRPG overworld: ground by cover, lit by its own sun, water, and trees drawn as little crowns.
fn draw_world(s: &Shard, light: &[f32], g: Option<&Growth>) -> Vec<[u8; 3]> {
    let mut px = vec![VOID; N * N];
    // streams: the wettest 2% of the land by the flow through it
    let mut flows: Vec<f32> = (0..N * N).filter(|i| s.land[*i]).map(|i| s.water[i]).collect();
    flows.sort_by(|a, b| b.total_cmp(a));
    let stream_at = flows.get(flows.len() / 50).copied().unwrap_or(f32::MAX).max(1.0);
    for i in 0..N * N {
        let (x, y) = (i % N, i / N);
        if !s.land[i] {
            if hash(x as i32, y as i32, 5) > 0.996 {
                px[i] = [200, 200, 255];
            }
            continue;
        }
        let k = 0.45 + 0.75 * light[i];
        let base: [f32; 3] = if s.lake[i] > 0.0 {
            [50.0, 120.0 + 60.0 * (1.0 - (s.lake[i] * 30.0).min(1.0)), 200.0]
        } else if s.water[i] > stream_at {
            [70.0, 150.0, 215.0]
        } else {
            match g.map(|g| (g.stage[i], g.tree[i])).unwrap_or((0, Tree::None)) {
                (0, _) => [150.0 - s.h[i] * 20.0, 135.0, 120.0],
                (1, _) => [128.0, 140.0, 84.0],
                (2, _) => [130.0, 196.0, 70.0],
                (3, _) => [104.0, 128.0, 52.0],
                (_, Tree::Conifer) => [34.0, 92.0, 78.0],
                (_, Tree::Willow) => [130.0, 180.0, 60.0],
                _ => [44.0, 118.0, 46.0],
            }
        };
        let k = if s.lake[i] > 0.0 { 1.0 } else { k };
        px[i] = [(base[0] * k).min(255.0) as u8, (base[1] * k).min(255.0) as u8, (base[2] * k).min(255.0) as u8];
    }
    // tree crowns: a lit top-left pixel and a dark shadow pixel below right, spaced on a jittered lattice
    if let Some(g) = g {
        for y in (2..N - 2).step_by(3) {
            for x in (2..N - 2).step_by(3) {
                let (jx, jy) = ((hash(x as i32, y as i32, 77) * 2.0) as usize, (hash(x as i32, y as i32, 78) * 2.0) as usize);
                let (x, y) = ((x + jx).min(N - 3), (y + jy).min(N - 3));
                let i = idx(x, y);
                if !s.land[i] || g.stage[i] < 3 || s.lake[i] > 0.0 {
                    continue;
                }
                if g.stage[i] == 3 && hash(x as i32, y as i32, 79) > 0.4 {
                    continue; // shrubland: sparse
                }
                let (lit, mid, dark): ([u8; 3], [u8; 3], [u8; 3]) = match g.tree[i] {
                    Tree::Conifer => ([70, 140, 90], [36, 92, 64], [16, 46, 40]),
                    Tree::Willow => ([170, 220, 110], [110, 170, 70], [50, 100, 50]),
                    _ => ([150, 210, 80], [70, 150, 50], [28, 80, 40]),
                };
                let lk = 0.6 + 0.5 * light[i];
                let sc = |c: [u8; 3]| [(c[0] as f32 * lk).min(255.0) as u8, (c[1] as f32 * lk).min(255.0) as u8, (c[2] as f32 * lk).min(255.0) as u8];
                px[i] = sc(mid);
                px[idx(x - 1, y - 1)] = sc(lit);
                px[idx(x + 1, y + 1)] = dark;
                if g.tree[i] == Tree::Conifer {
                    px[idx(x, y - 1)] = sc(mid);
                }
            }
        }
    }
    px
}

fn save(name: &str, px: &[[u8; 3]]) {
    let mut rgba = Vec::with_capacity(N * N * 4);
    for p in px {
        rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
    }
    susuki::render::write_png(Path::new(&format!("out/genesis/{name}.png")), &rgba, N as u32, N as u32).expect("png");
}

fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn ramp(stops: &[[f32; 3]], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 0.9999) * (stops.len() - 1) as f32;
    let k = t as usize;
    let c = lerp(stops[k], stops[k + 1], t - k as f32);
    [c[0] as u8, c[1] as u8, c[2] as u8]
}

const VOID: [u8; 3] = [16, 12, 34];

fn shade(s: &Shard, x: usize, y: usize) -> f32 {
    if x == 0 || y == 0 || x == N - 1 || y == N - 1 {
        return 1.0;
    }
    let gx = s.h[idx(x + 1, y)] - s.h[idx(x - 1, y)];
    let gy = s.h[idx(x, y + 1)] - s.h[idx(x, y - 1)];
    (1.0 + (gx + gy) * -6.0).clamp(0.45, 1.35)
}

fn draw_height(s: &Shard, water: bool) -> Vec<[u8; 3]> {
    let stops = [[70.0, 110.0, 60.0], [120.0, 160.0, 70.0], [170.0, 150.0, 100.0], [140.0, 120.0, 110.0], [235.0, 235.0, 240.0]];
    (0..N * N)
        .map(|i| {
            let (x, y) = (i % N, i / N);
            if !s.land[i] {
                // stars in the Void
                return if hash(x as i32, y as i32, 5) > 0.995 { [200, 200, 255] } else { VOID };
            }
            if water && s.lake[i] > 0.0 {
                return ramp(&[[90.0, 170.0, 220.0], [30.0, 80.0, 160.0]], (s.lake[i] * 30.0).min(1.0));
            }
            if water && s.water[i] > 60.0 {
                return [70, 150, 220];
            }
            let c = ramp(&stops, s.h[i] / 1.2);
            let k = shade(s, x, y);
            [((c[0] as f32) * k).min(255.0) as u8, ((c[1] as f32) * k).min(255.0) as u8, ((c[2] as f32) * k).min(255.0) as u8]
        })
        .collect()
}

fn draw_field(s: &Shard, v: &[f32], stops: &[[f32; 3]]) -> Vec<[u8; 3]> {
    (0..N * N).map(|i| if s.land[i] { ramp(stops, v[i]) } else { VOID }).collect()
}

/// The whole run for one seed, in order: light, land, water, vegetation (at a few ages).
fn full(seed: u64) {
    let t0 = std::time::Instant::now();
    let b = settle(seed);
    let sk = sky(&b, seed);
    // 1. light: the bare sky over the bubble, brighter toward the sun's bearing
    let mut sky_px = vec![VOID; N * N];
    for y in 0..N {
        for x in 0..N {
            let (dx, dy) = ((x as f32 - N as f32 * 0.5) / N as f32, (y as f32 - N as f32 * 0.5) / N as f32);
            let toward = (dx * sk.dir[0] + dy * sk.dir[1]) * 1.6 + 0.4;
            let glow = (1.0 - (dx * dx + dy * dy).sqrt() * 2.2).max(0.0) * sk.strength * (0.6 + 0.4 * toward.clamp(0.0, 1.0));
            sky_px[idx(x, y)] = [(16.0 + 200.0 * glow) as u8, (12.0 + 170.0 * glow) as u8, (34.0 + 120.0 * glow) as u8];
        }
    }
    save(&format!("{seed}-full-1-light"), &sky_px);
    // 2. land
    let mut s = crystal(&b, seed, CELLS * 2);
    let dry = Shard { h: s.h.clone(), land: s.land.clone(), water: vec![0.0; N * N], lake: vec![0.0; N * N], silt: vec![0.0; N * N] };
    save(&format!("{seed}-full-2-land"), &draw_world(&dry, &sunlight(&dry, &sk), None));
    // 3. water
    erode(&mut s, &b, seed);
    lakes(&mut s);
    let light = sunlight(&s, &sk);
    save(&format!("{seed}-full-3-water"), &draw_world(&s, &light, None));
    // 4. vegetation over the years
    let mut c = climate(&s, &b);
    c.sun = light.clone();
    let t1 = std::time::Instant::now();
    for years in [5u32, 25, 80] {
        let g = succession(&s, &c, &b, seed, years);
        save(&format!("{seed}-full-4-veg-{years}"), &draw_world(&s, &light, Some(&g)));
    }
    println!("seed {seed}: whole run {:.0} ms (succession {:.0} ms for 5 + 25 + 80 years)", t0.elapsed().as_secs_f64() * 1e3, t1.elapsed().as_secs_f64() * 1e3);
}

/// The whole run for `seed` at `years`, written for the engine (examples/novum/land.rs reads it): the land's box and
/// per tile its height, standing water, stream flag, sunlight, cover stage and tree kind.
fn export(seed: u64, years: u32) {
    let b = settle(seed);
    let sk = sky(&b, seed);
    let cells = std::env::var("GENESIS_CELLS").ok().and_then(|v| v.parse().ok()).unwrap_or(CELLS * 2);
    let mut s = crystal(&b, seed, cells);
    erode(&mut s, &b, seed);
    lakes(&mut s);
    let light = sunlight(&s, &sk);
    let mut c = climate(&s, &b);
    c.sun = light.clone();
    let g = succession(&s, &c, &b, seed, years);
    let mut flows: Vec<f32> = (0..N * N).filter(|i| s.land[*i]).map(|i| s.water[i]).collect();
    flows.sort_by(|a, b| b.total_cmp(a));
    let stream_at = flows.get(flows.len() / 50).copied().unwrap_or(f32::MAX).max(1.0);
    let (mut x0, mut y0, mut x1, mut y1) = (N, N, 0, 0);
    for i in 0..N * N {
        if s.land[i] {
            let (x, y) = (i % N, i / N);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    let m = 2;
    let (x0, y0, x1, y1) = (x0.saturating_sub(m), y0.saturating_sub(m), (x1 + m).min(N - 1), (y1 + m).min(N - 1));
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut out = Vec::new();
    out.extend_from_slice(b"SHR2");
    for v in [w as u32, h as u32, seed as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for v in b.0 {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let mut hmax = 0f32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let i = idx(x, y);
            hmax = hmax.max(s.h[i]);
            let flags = s.land[i] as u8 | ((s.land[i] && s.water[i] > stream_at) as u8) << 1;
            let tree = match g.tree[i] { Tree::None => 0u8, Tree::Broadleaf => 1, Tree::Conifer => 2, Tree::Willow => 3 };
            for v in [if s.land[i] { s.h[i] } else { 0.0 }, s.lake[i], light[i]] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&[flags, g.stage[i], tree, 0]);
            // the site, 0..255 each: warmth, wetness, bare soil, wind
            let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            out.extend_from_slice(&[q(c.warm[i]), q(c.wet[i]), q(c.soil[i]), q(c.wind[i])]);
        }
    }
    let path = format!("out/shard-{seed}.bin");
    std::fs::write(&path, &out).expect("write shard");
    println!("seed {seed} at {years} years: {w} x {h} tiles, highest {hmax:.2}, written to {path}");
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--export") {
        let seed = std::env::args().nth(2).and_then(|a| a.parse().ok()).unwrap_or(7);
        let years = std::env::args().nth(3).and_then(|a| a.parse().ok()).unwrap_or(80);
        export(seed, years);
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--full") {
        std::fs::create_dir_all("out/genesis").ok();
        for a in std::env::args().skip(2) {
            if let Ok(seed) = a.parse() {
                full(seed);
            }
        }
        return;
    }
    let seeds: Vec<u64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let seeds = if seeds.is_empty() { vec![7, 42, 1001] } else { seeds };
    std::fs::create_dir_all("out/genesis").ok();
    for seed in seeds {
        let t0 = std::time::Instant::now();
        let b = settle(seed);
        let names = ["stone/wind", "water/flame", "light/dark", "life/death", "void/dream"];
        let desc: Vec<String> = names.iter().zip(b.0.iter()).map(|(n, v)| format!("{n} {v:+.2}")).collect();
        println!("seed {seed}: {}", desc.join(", "));
        let mut s = crystal(&b, seed, CELLS);
        save(&format!("{seed}-2-condensed"), &draw_height(&s, false));
        erode(&mut s, &b, seed);
        lakes(&mut s);
        save(&format!("{seed}-3-water"), &draw_height(&s, true));
        let c = climate(&s, &b);
        save(&format!("{seed}-4a-warmth"), &draw_field(&s, &c.warm, &[[60.0, 90.0, 200.0], [230.0, 220.0, 120.0], [230.0, 80.0, 40.0]]));
        save(&format!("{seed}-4b-sun"), &draw_field(&s, &c.sun, &[[40.0, 30.0, 80.0], [250.0, 230.0, 140.0]]));
        save(&format!("{seed}-4c-wind"), &draw_field(&s, &c.wind, &[[40.0, 60.0, 60.0], [220.0, 240.0, 255.0]]));
        save(&format!("{seed}-4d-moisture"), &draw_field(&s, &c.wet, &[[200.0, 170.0, 110.0], [60.0, 120.0, 220.0]]));
        save(&format!("{seed}-4e-soil"), &draw_field(&s, &c.soil, &[[150.0, 150.0, 150.0], [110.0, 80.0, 50.0], [60.0, 40.0, 25.0]]));
        println!("  stages 1-4 in {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
        // the same seed as mana is paid for more land
        for (k, g) in [1.0f32, 1.25, 1.5, 1.75].iter().enumerate() {
            let mut s = crystal(&b, seed, (CELLS as f32 * g * g) as usize);
            erode(&mut s, &b, seed);
            lakes(&mut s);
            let tiles = s.land.iter().filter(|l| **l).count();
            save(&format!("{seed}-5-grown-{k}"), &draw_height(&s, true));
            println!("  grown x{g}: {tiles} land tiles");
        }
        std::fs::write(format!("out/genesis/{seed}-1-balance.txt"), desc.join("\n")).ok();
    }
}
