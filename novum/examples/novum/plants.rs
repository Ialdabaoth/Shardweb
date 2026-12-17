//! Small plants grown by the rules botany has for them, at any age from 0 (a seed just up) to 1 (in full flower or
//! fruit). Where trees (grow.rs) are shaped by competing for light, small plants are shaped by their development:
//!
//! - Phyllotaxis: each new leaf or floret stands 137.5 degrees (the golden angle) round from the last, so none shades
//!   the one below. Corn and grasses are distichous instead (180 degrees, two ranks).
//! - Plastochron: leaves appear one after another at a steady pace, and each expands along an S-curve after it appears,
//!   so the youngest leaves are the smallest and the innermost.
//! - Vogel's spiral: the florets of a daisy or sunflower head sit at radius c * sqrt(n), angle n * 137.5 degrees.
//! - Racemes open from the bottom up (acropetally): a lupine has open flowers below and buds above.
//! - Circinate vernation: a fern frond starts as a coiled fiddlehead and unrolls as it grows.
//! - Tillering: a grass clump adds shoots from its base; it heads up (sends up seed stalks) when mature.
//! - Moss spreads as a colony over moist, shaded ground, cushion by cushion, and raises spore capsules when mature.
//!
//! Everything is deterministic from (kind, age, seed). Shading follows the trees: a plant's leaves take most of
//! their light from the plant's overall form, in the ramp's few bands, lit from the upper left.

use crate::grow::{add, band, cross, dot, hash, lit, mul, rotate, sub, unit, Rng, Sheet, LIGHT, V3};
use std::f32::consts::PI;

const GOLDEN: f32 = 2.399_963;

pub const LEAF: [[u8; 3]; 4] = [[28, 84, 54], [52, 134, 50], [104, 182, 58], [190, 230, 110]];
const DEEP_LEAF: [[u8; 3]; 4] = [[22, 64, 58], [36, 108, 70], [76, 158, 80], [150, 210, 120]];
const GRASS: [[u8; 3]; 4] = [[30, 86, 52], [48, 132, 50], [92, 178, 52], [190, 232, 110]];
const STRAW: [[u8; 3]; 4] = [[120, 92, 40], [176, 140, 60], [222, 192, 104], [250, 236, 170]];
const MOSS: [[u8; 3]; 4] = [[30, 72, 40], [62, 120, 40], [118, 170, 52], [190, 220, 90]];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Grass,
    Fern,
    Daisy,
    Lupine,
    Sunflower,
    Lettuce,
    Carrot,
    Corn,
    Pumpkin,
    Tomato,
    Moss,
}

impl Kind {
    pub const ALL: [Kind; 11] = [Kind::Grass, Kind::Fern, Kind::Daisy, Kind::Lupine, Kind::Sunflower, Kind::Lettuce, Kind::Carrot, Kind::Corn, Kind::Pumpkin, Kind::Tomato, Kind::Moss];

    /// Sheet size: w, h, slices.
    pub fn size(self) -> (usize, usize, usize) {
        match self {
            Kind::Grass => (20, 20, 20),
            Kind::Fern => (28, 28, 18),
            Kind::Daisy => (16, 16, 18),
            Kind::Lupine => (16, 16, 28),
            Kind::Sunflower => (24, 24, 44),
            Kind::Lettuce => (18, 18, 10),
            Kind::Carrot => (16, 16, 14),
            Kind::Corn => (28, 28, 48),
            Kind::Pumpkin => (40, 40, 12),
            Kind::Tomato => (24, 24, 26),
            Kind::Moss => (24, 24, 8),
        }
    }
}

/// S-curve growth: 0 before `start`, 1 after `start + span`.
fn grow(age: f32, start: f32, span: f32) -> f32 {
    let t = ((age - start) / span).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

struct Pen<'a> {
    s: &'a mut Sheet,
    /// The plant's middle and size, for shading it as one form.
    centre: V3,
    radii: V3,
}

impl Pen<'_> {
    fn put(&mut self, p: V3, c: [u8; 3]) {
        self.s.set(p[2].round() as i32, (p[0] - 0.5).round() as i32, (p[1] - 0.5).round() as i32, c);
    }

    /// A pixel in `ramp`'s band for `t`, facing `n`, so the engine can relight it.
    fn put_lit(&mut self, p: V3, ramp: &[[u8; 3]; 4], n: V3, t: f32) {
        self.s.set_lit(p[2].round() as i32, (p[0] - 0.5).round() as i32, (p[1] - 0.5).round() as i32, ramp, n, t);
    }

    /// Light at `p` with its own normal `n`, mostly from the plant's form.
    fn shade(&self, p: V3, n: V3, form: f32) -> f32 {
        let nb = self.blend(p, n, form);
        0.1 + 0.85 * (dot(nb, LIGHT) * 0.5 + 0.5).powf(1.4)
    }

    /// The normal the light sees at `p`: `form` of the plant's overall shape, the rest the surface's own `n`.
    fn blend(&self, p: V3, n: V3, form: f32) -> V3 {
        let r = sub(p, self.centre);
        let f = unit([r[0] / (self.radii[0] * self.radii[0]), r[1] / (self.radii[1] * self.radii[1]), r[2] / (self.radii[2] * self.radii[2])]);
        unit(add(mul(f, form), mul(unit(n), 1.0 - form)))
    }

    /// A thin stem along a curve through `pts`, one px wide, shaded by height.
    fn stem(&mut self, pts: &[V3], ramp: &[[u8; 3]; 4]) {
        for w in pts.windows(2) {
            let n = (crate::grow::len(sub(w[1], w[0])) * 3.0).ceil().max(1.0) as usize;
            for i in 0..=n {
                let p = add(w[0], mul(sub(w[1], w[0]), i as f32 / n as f32));
                let side = sub(w[1], w[0]);
                let n = [-side[1], side[0], 0.4];
                let t = 0.25 + 0.5 * lit(n);
                self.put_lit(p, ramp, n, t);
            }
        }
    }

    /// A blade or strap leaf: from `o` it rises along `d` and arches over by `arch` (0 straight, 1 hanging), `l` px long,
    /// up to `w` px wide, darker at the base and lighter toward the tip.
    fn blade(&mut self, o: V3, d: V3, l: f32, w: f32, arch: f32, ramp: &[[u8; 3]; 4]) {
        let d = unit(d);
        let flat = unit([d[0], d[1], 0.0]);
        let side = unit(cross(flat, [0.0, 0.0, 1.0]));
        let steps = (l * 3.0).ceil() as usize;
        for i in 0..=steps {
            let s = i as f32 / steps as f32;
            // the blade turns over as it goes: its direction swings from `d` toward out-and-down
            let dir = unit(add(mul(d, 1.0 - arch * s), mul(add(flat, [0.0, 0.0, -0.6]), arch * s)));
            let p = add(o, mul(add(mul(d, 1.0 - arch * s * 0.5), mul(dir, arch * s * 0.5)), s * l));
            let half = w * (1.0 - s).powf(0.6) * 0.5;
            let n = unit(cross(side, dir));
            let n = if n[2] < 0.0 { mul(n, -1.0) } else { n };
            let nb = self.blend(p, n, 0.5);
            let base = self.shade(p, n, 0.5) + 0.12 * s;
            let mut v = -half;
            loop {
                self.put_lit(add(p, mul(side, v)), ramp, nb, base + if v.abs() > half - 0.5 && half > 0.6 { -0.12 } else { 0.0 });
                v += 0.5;
                if v > half {
                    break;
                }
            }
        }
    }

    /// A broad leaf: a spray (grow.rs) shaded with the plant's form.
    fn leaf(&mut self, o: V3, d: V3, l: f32, w: f32, droop: f32, ramp: &[[u8; 3]; 4], seed: u32) {
        let form = (self.centre, self.radii);
        self.s.spray(o, d, l, w, droop, ramp, seed, 0.1, form, 0.55);
    }

    /// A shaded ball or ellipsoid (fruit, bud, head), `ribs` darkening between its segments.
    fn ball(&mut self, c: V3, r: V3, ramp: &[[u8; 3]; 4], ribs: f32) {
        for z in (c[2] - r[2]).floor() as i32..=(c[2] + r[2]).ceil() as i32 {
            for y in (c[1] - r[1] - 1.0).floor() as i32..=(c[1] + r[1] + 1.0).ceil() as i32 {
                for x in (c[0] - r[0] - 1.0).floor() as i32..=(c[0] + r[0] + 1.0).ceil() as i32 {
                    let q = [(x as f32 + 0.5 - c[0]) / r[0], (y as f32 + 0.5 - c[1]) / r[1], (z as f32 + 0.5 - c[2]) / r[2]];
                    if dot(q, q) > 1.0 {
                        continue;
                    }
                    let mut t = 0.12 + 0.85 * (dot(unit(q), LIGHT) * 0.5 + 0.5).powf(1.3);
                    if ribs > 0.0 && (q[1].atan2(q[0]) * ribs).cos() > 0.75 {
                        t -= 0.2;
                    }
                    self.s.set_lit(z, x, y, ramp, unit(q), t);
                }
            }
        }
    }

    /// A flower head facing along `n`: a disc of `disc` px radius in Vogel's spiral, ringed by `rays` petals out to
    /// `r` px. `open` 0..1 spreads the petals from upright (a bud) to flat.
    fn head(&mut self, c: V3, n: V3, r: f32, disc: f32, rays: usize, petal: [[u8; 3]; 2], centre: [[u8; 3]; 2], open: f32) {
        let n = unit(n);
        let u = unit(cross(n, if n[2].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] }));
        let v = cross(n, u);
        let lit_face = dot(n, LIGHT) > 0.1;
        // the petals
        if rays > 0 {
            let steps = (r * 4.0).ceil() as usize;
            for k in 0..rays {
                let a = k as f32 / rays as f32 * 2.0 * PI + (k % 2) as f32 * 0.1;
                let out = add(mul(u, a.cos()), mul(v, a.sin()));
                // a bud's petals stand up along n; open ones lie flat in the face
                let dir = unit(add(mul(out, open), mul(n, 1.0 - open)));
                for i in 0..=steps {
                    let s = disc * 0.8 + (r - disc * 0.8) * i as f32 / steps as f32;
                    let p = add(c, mul(dir, s));
                    let c2 = if (k % 3 == 0) == lit_face { petal[0] } else { petal[1] };
                    self.put(p, c2);
                }
            }
        }
        // the disc: florets in Vogel's spiral, alternating two tones so the spiral shows
        let count = (disc * disc * 3.0) as usize + 1;
        for i in 0..count {
            let rr = disc * ((i as f32 + 0.5) / count as f32).sqrt();
            let a = i as f32 * GOLDEN;
            let p = add(add(c, mul(u, rr * a.cos())), mul(v, rr * a.sin()));
            self.put(add(p, mul(n, 0.3)), if i % 2 == 0 { centre[0] } else { centre[1] });
        }
    }
}

/// Grows a plant of `kind` to `age` (0..1).
pub fn plant(kind: Kind, age: f32, seed: u64) -> Sheet {
    let (w, h, count) = kind.size();
    let mut sheet = Sheet::new(w, h, count);
    let base = [w as f32 / 2.0, h as f32 / 2.0, 0.0];
    let mut rng = Rng::new(seed + kind as u64 * 977);
    let a = age.clamp(0.0, 1.0);
    let radii = [w as f32 * 0.45 * (0.4 + 0.6 * a), h as f32 * 0.45 * (0.4 + 0.6 * a), count as f32 * 0.5 * (0.4 + 0.6 * a)];
    let centre = add(base, [0.0, 0.0, radii[2] * 0.9]);
    let mut pen = Pen { s: &mut sheet, centre, radii };
    let h_ = |n: usize, k: u32| hash(n as i32, k as i32, seed as i32) % 1000;
    match kind {
        Kind::Grass => {
            // tillers come one after another; each has three or four blades, the newest in the middle
            let tillers = 1 + (a * 9.0) as usize;
            for t in 0..tillers {
                let ang = t as f32 * GOLDEN;
                let off = [ang.cos() * (t as f32).sqrt() * 0.9, ang.sin() * (t as f32).sqrt() * 0.9, 0.0];
                let born = t as f32 / 10.0;
                for b in 0..4 {
                    let grown = grow(a, born + b as f32 * 0.06, 0.35);
                    if grown <= 0.0 {
                        continue;
                    }
                    let lean = ang + (b as f32 - 1.5) * 0.7;
                    let d = unit([lean.cos() * 0.45, lean.sin() * 0.45, 1.0]);
                    pen.blade(add(base, off), d, 4.0 + 12.0 * grown * (0.8 + h_(t * 4 + b, 1) as f32 / 4000.0), 1.6, 0.55, &GRASS);
                }
                // mature tillers head up: a straw stalk with a nodding panicle of seeds
                if a > 0.7 && t % 3 == 0 {
                    let hd = grow(a, 0.7, 0.25);
                    let top = add(add(base, off), [ang.cos() * 2.0, ang.sin() * 2.0, 10.0 + 8.0 * hd]);
                    pen.stem(&[add(base, off), top], &STRAW);
                    // a nodding panicle: spikelets hang off the bending tip on short spreading branches
                    for k in 0..6 {
                        let sp = add(top, [ang.cos() * k as f32 * 0.6, ang.sin() * k as f32 * 0.6, -(k as f32) * 0.5]);
                        let fan = if k % 2 == 0 { 1.0 } else { -1.0 };
                        pen.put(sp, band(&STRAW, 0.35));
                        pen.put(add(sp, [-ang.sin() * fan * 1.2, ang.cos() * fan * 1.2, -0.4]), band(&STRAW, 0.45 + 0.3 * hd));
                    }
                }
            }
        }
        Kind::Fern => {
            // fronds rise from the crown in a spiral; each starts as a coiled fiddlehead and unrolls as it grows
            let fronds = 2 + (a * 7.0) as usize;
            for f in 0..fronds {
                let born = f as f32 / 9.0;
                let g = grow(a, born, 0.45);
                if g <= 0.0 {
                    continue;
                }
                let ang = f as f32 * GOLDEN;
                let out = [ang.cos(), ang.sin(), 0.0];
                let l = 4.0 + 10.0 * g;
                // the rachis: up and out, its tip still curled by (1 - g)
                let mut pts = Vec::new();
                let mut p = base;
                let mut dir = unit([out[0] * 0.5, out[1] * 0.5, 1.0]);
                let steps = 24;
                for i in 0..=steps {
                    let s = i as f32 / steps as f32;
                    pts.push(p);
                    // the curl: past the unrolled part the frond bends ever tighter
                    let curl = if s > g { 0.55 } else { 0.06 + 0.04 * s };
                    let axis = unit(cross(dir, [0.0, 0.0, 1.0]));
                    dir = unit(rotate(dir, axis, -curl * (if s > g { 1.0 } else { 0.4 })));
                    p = add(p, mul(dir, l / steps as f32));
                    // pinnae: small leaflets both sides along the unrolled part
                    if s <= g && i % 2 == 0 && i > 2 {
                        let side = unit(cross(dir, [0.0, 0.0, 1.0]));
                        let pl = (1.0 - s) * 3.5 + 0.8;
                        for sg in [-1.0f32, 1.0] {
                            let d = unit(add(mul(side, sg), mul(dir, 0.4)));
                            pen.blade(p, add(d, [0.0, 0.0, -0.2]), pl, 1.2, 0.2, &DEEP_LEAF);
                        }
                    }
                }
                pen.stem(&pts, &DEEP_LEAF);
            }
        }
        Kind::Daisy => {
            // a rosette of spoon leaves, then a stalk; the head opens at maturity
            let leaves = 3 + (a * 7.0) as usize;
            for i in 0..leaves {
                let ang = i as f32 * GOLDEN;
                let g = grow(a, i as f32 * 0.05, 0.3);
                pen.leaf(add(base, [0.0, 0.0, 0.5]), [ang.cos(), ang.sin(), 0.15], 2.0 + 3.5 * g, 1.3, 0.6, &LEAF, i as u32);
            }
            let st = grow(a, 0.35, 0.4);
            if st > 0.0 {
                let top = add(base, [0.6, 0.4, 3.0 + 11.0 * st]);
                pen.stem(&[base, add(base, [0.3, 0.1, 6.0 * st]), top], &LEAF);
                let open = grow(a, 0.65, 0.3);
                pen.head(top, [0.15, 0.35, 1.0], 1.5 + 2.5 * open, 1.2, if a > 0.55 { 12 } else { 0 }, [[255, 255, 250], [214, 220, 236]], [[255, 210, 60], [230, 160, 40]], open);
            }
        }
        Kind::Lupine => {
            // palmate leaves at the base; a raceme that opens from the bottom up
            let leaves = 2 + (a * 5.0) as usize;
            for i in 0..leaves {
                let ang = i as f32 * GOLDEN;
                let g = grow(a, i as f32 * 0.06, 0.3);
                let o = add(base, [ang.cos() * 1.5, ang.sin() * 1.5, 2.0 + g * 2.0]);
                for k in 0..7 {
                    let la = k as f32 / 7.0 * 2.0 * PI;
                    pen.leaf(o, [la.cos(), la.sin(), 0.05], 1.0 + 2.4 * g, 0.8, 0.4, &LEAF, (i * 7 + k) as u32);
                }
            }
            let st = grow(a, 0.3, 0.45);
            if st > 0.0 {
                let height = 6.0 + 20.0 * st;
                pen.stem(&[base, add(base, [0.0, 0.0, height])], &LEAF);
                let florets = (height * 2.0) as usize;
                let colours = [[[150, 110, 230], [96, 64, 180]], [[240, 130, 190], [190, 70, 140]], [[110, 150, 250], [60, 90, 200]]];
                let col = colours[(seed % 3) as usize];
                for i in 0..florets {
                    let z = height * 0.4 + height * 0.6 * i as f32 / florets as f32;
                    let ang = i as f32 * GOLDEN;
                    // open from the bottom up: florets below the line `a` has reached are flowers, above it buds
                    let frac = i as f32 / florets as f32;
                    let open = frac < (a - 0.45) * 2.2;
                    let r = (1.0 - frac) * 1.8 + 0.5;
                    let p = add(base, [ang.cos() * r, ang.sin() * r, z]);
                    if open {
                        pen.put(p, if dot([ang.cos(), ang.sin(), 0.3], LIGHT) > 0.0 { col[0] } else { col[1] });
                        pen.put(add(p, [0.0, 0.0, 1.0]), col[0]);
                    } else {
                        pen.put(p, band(&LEAF, 0.6));
                    }
                }
            }
        }
        Kind::Sunflower => {
            // a tall stalk with alternate (spiral) big leaves; the head nods toward the sun (the front, +y)
            let st = grow(a, 0.0, 0.8);
            let height = 6.0 + 34.0 * st;
            let tip = add(base, [0.0, 1.5 * st, height]);
            pen.ball(add(base, [0.0, 0.0, height * 0.5]), [0.9, 0.9, height * 0.5], &LEAF, 0.0);
            let leaves = 2 + (st * 9.0) as usize;
            for i in 0..leaves {
                let z = height * (i as f32 + 0.5) / (leaves as f32 + 0.5);
                let ang = i as f32 * GOLDEN;
                let size = 3.0 + 5.0 * (1.0 - i as f32 / leaves as f32) * st;
                pen.leaf(add(base, [0.0, 0.0, z]), [ang.cos(), ang.sin(), 0.2], size, size * 0.55, size * 0.35, &LEAF, i as u32);
            }
            let bloom = grow(a, 0.6, 0.35);
            let r = 2.0 + 5.0 * bloom;
            pen.head(tip, [0.0, 0.8, 0.6], r, r * 0.62, if a > 0.55 { 21 } else { 0 }, [[255, 214, 50], [232, 160, 30]], [[92, 56, 30], [140, 90, 40]], bloom);
        }
        Kind::Lettuce => {
            // a rosette in the golden spiral: old leaves big and outside, young ones small and cupped in the heart
            let leaves = 3 + (a * 16.0) as usize;
            for i in 0..leaves {
                let ang = i as f32 * GOLDEN;
                let age_leaf = (leaves - i) as f32 / leaves as f32;
                let l = 2.0 + 6.0 * age_leaf * a.max(0.25);
                let up = 0.2 + (1.0 - age_leaf) * 1.4;
                let ramp = if age_leaf < 0.4 { [[60, 140, 50], [110, 190, 60], [170, 226, 90], [226, 250, 160]] } else { LEAF };
                pen.leaf(add(base, [0.0, 0.0, 0.6 + (1.0 - age_leaf) * 1.5]), [ang.cos(), ang.sin(), up], l, l * 0.55, l * 0.15, &ramp, i as u32);
            }
        }
        Kind::Carrot => {
            // feathery compound leaves (finely divided sprays) above an orange shoulder that swells with age
            let leaves = 2 + (a * 4.0) as usize;
            for i in 0..leaves {
                let ang = i as f32 * GOLDEN;
                let g = grow(a, i as f32 * 0.05, 0.35);
                let o = add(base, [0.0, 0.0, 1.0]);
                // the petiole leans out and arches; the frond is divided twice, so it reads as lace, not a paddle
                let mid = add(o, [ang.cos() * 2.5 * g, ang.sin() * 2.5 * g, 2.0 + 6.0 * g]);
                let tip = add(o, [ang.cos() * 5.5 * g, ang.sin() * 5.5 * g, 2.5 + 6.5 * g]);
                pen.stem(&[o, mid, tip], &LEAF);
                for k in 0..4 {
                    let s = 0.35 + 0.65 * k as f32 / 4.0;
                    let p = if s < 0.5 { add(o, mul(sub(mid, o), s * 2.0)) } else { add(mid, mul(sub(tip, mid), s * 2.0 - 1.0)) };
                    let pl = (1.6 + 1.6 * (1.0 - s)) * g;
                    for sg in [-1.0f32, 1.0] {
                        let side = unit([-ang.sin() * sg + ang.cos() * 0.3, ang.cos() * sg + ang.sin() * 0.3, 0.1]);
                        // a pinna and its two or three pinnules, each a single pixel spur
                        for j in 0..(pl.ceil() as usize + 1) {
                            let q = add(p, mul(side, j as f32 * 0.9));
                            pen.put(q, band(&LEAF, 0.45 + 0.4 * s + (j % 2) as f32 * 0.1));
                            if j % 2 == 1 {
                                pen.put(add(q, [ang.cos() * 0.8, ang.sin() * 0.8, 0.5]), band(&LEAF, 0.7 + 0.2 * s));
                            }
                        }
                    }
                }
            }
            let root = grow(a, 0.3, 0.6);
            if root > 0.0 {
                pen.ball(add(base, [0.0, 0.0, 0.0]), [0.8 + 1.0 * root, 0.8 + 1.0 * root, 0.6 + 0.6 * root], &[[150, 60, 20], [220, 110, 30], [250, 150, 50], [255, 196, 110]], 0.0);
            }
        }
        Kind::Corn => {
            // a jointed stalk with leaves in two ranks (180 degrees apart), long and arching; a tassel at the top and
            // an ear with silk part way up once it is mature
            let st = grow(a, 0.0, 0.75);
            let height = 6.0 + 38.0 * st;
            pen.ball(add(base, [0.0, 0.0, height * 0.5]), [1.1, 1.1, height * 0.5], &[[60, 110, 40], [100, 160, 50], [150, 200, 70], [200, 230, 120]], 0.0);
            let leaves = 2 + (st * 9.0) as usize;
            let rank = (h_(0, 3) as f32 / 1000.0) * PI;
            for i in 0..leaves {
                let z = height * (i as f32 + 0.6) / (leaves as f32 + 0.8);
                let ang = rank + if i % 2 == 0 { 0.0 } else { PI } + i as f32 * 0.32 + (h_(i, 4) as f32 / 1000.0 - 0.5) * 0.5;
                pen.blade(add(base, [0.0, 0.0, z]), [ang.cos(), ang.sin(), 0.9], 8.0 + 8.0 * st * (1.0 - 0.4 * i as f32 / leaves as f32), 2.2, 0.75, &GRASS);
            }
            if a > 0.65 {
                let top = add(base, [0.0, 0.0, height]);
                for k in 0..6 {
                    let ang = k as f32 / 6.0 * 2.0 * PI;
                    pen.stem(&[top, add(top, [ang.cos() * 2.5, ang.sin() * 2.5, 2.5]), add(top, [ang.cos() * 3.5, ang.sin() * 3.5, 1.0])], &STRAW);
                }
                let ear = grow(a, 0.7, 0.25);
                let at = add(base, [rank.cos() * 1.8, rank.sin() * 1.8, height * 0.45]);
                pen.ball(at, [1.0 + 0.6 * ear, 1.0 + 0.6 * ear, 2.0 + 2.0 * ear], &[[60, 120, 40], [100, 170, 60], [170, 210, 90], [230, 240, 150]], 0.0);
                for k in 0..4 {
                    pen.put(add(at, [0.3 * k as f32, 0.2, 2.5 + 2.0 * ear + k as f32 * 0.5]), [180, 110, 60]);
                }
            }
        }
        Kind::Pumpkin => {
            // a vine creeping over the ground in a loose spiral, a big palmate leaf at each node, curling tendrils,
            // and a ribbed fruit that swells once the vine is mature
            let nodes = 3 + (a * 14.0) as usize;
            let mut p = base;
            let mut heading = (h_(0, 5) as f32 / 1000.0) * 2.0 * PI;
            let mut pts = vec![p];
            for i in 0..nodes {
                heading += 0.3 + (h_(i, 6) as f32 / 1000.0 - 0.5) * 0.5;
                p = add(p, [heading.cos() * 1.7, heading.sin() * 1.7, 0.0]);
                p[0] = p[0].clamp(3.0, 37.0);
                p[1] = p[1].clamp(3.0, 37.0);
                pts.push(add(p, [0.0, 0.0, 0.5]));
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let la = heading + side * 1.3;
                // a palmate leaf held up on its petiole: five lobes fanned out, the middle one longest
                let size = 1.5 + 2.5 * grow(a, i as f32 / 20.0, 0.3);
                let lo = add(p, [la.cos() * 1.2, la.sin() * 1.2, 1.0 + size * 0.5]);
                pen.stem(&[add(p, [0.0, 0.0, 0.5]), lo], &LEAF);
                for k in 0..5 {
                    let ka = la + (k as f32 - 2.0) * 0.55;
                    let kl = size * (1.0 - 0.18 * (k as f32 - 2.0).abs());
                    pen.leaf(lo, [ka.cos(), ka.sin(), 0.25], kl, kl * 0.6, kl * 0.25, &LEAF, (i * 5 + k) as u32);
                }
                if i % 3 == 1 {
                    // a tendril: a little coil
                    for k in 0..10 {
                        let t = k as f32 * 0.7;
                        pen.put(add(p, [(heading - side * 1.2).cos() * 1.5 + t.cos() * 0.8, (heading - side * 1.2).sin() * 1.5 + t.sin() * 0.8, 0.5 + k as f32 * 0.1]), band(&LEAF, 0.7));
                    }
                }
            }
            pen.stem(&pts, &LEAF);
            let fruit = grow(a, 0.55, 0.45);
            if fruit > 0.0 {
                let at = pts[pts.len() / 3];
                let r = 1.2 + 4.5 * fruit;
                let ramp = if fruit < 0.6 { [[50, 100, 40], [90, 150, 50], [150, 190, 70], [200, 220, 120]] } else { [[150, 60, 20], [226, 112, 30], [250, 160, 50], [255, 210, 120]] };
                pen.ball(add(at, [1.5, 1.5, r * 0.8]), [r * 1.15, r * 1.15, r * 0.85], &ramp, 4.0);
                pen.put(add(at, [1.5, 1.5, r * 1.7]), [80, 110, 40]);
            }
        }
        Kind::Tomato => {
            // sympodial: the stem ends in a flower truss and a side shoot takes over, again and again, so it zigzags
            // up; compound leaves between, green fruit ripening red from the lowest truss up
            let units = 1 + (a * 6.0) as usize;
            let mut p = base;
            let mut lean = (h_(0, 7) as f32 / 1000.0) * 2.0 * PI;
            let mut fruit: Vec<(V3, [[u8; 3]; 4])> = Vec::new();
            let mut flowers: Vec<V3> = Vec::new();
            for u in 0..units {
                lean += PI * 0.8;
                let next = add(p, [lean.cos() * 1.5, lean.sin() * 1.5, 3.2 + 0.6 * a]);
                pen.stem(&[p, next], &LEAF);
                // two compound leaves per unit
                for k in 0..2 {
                    let la = lean + PI * 0.5 + k as f32 * PI + (u as f32) * 0.4;
                    let o = add(p, mul(sub(next, p), 0.5));
                    // a compound leaf: a drooping rachis with leaflets in pairs and one at the end
                    let rl = 6.0 + 2.0 * a;
                    let mut q = o;
                    for j in 0..4 {
                        let d = unit([la.cos(), la.sin(), 0.35 - j as f32 * 0.35]);
                        let nq = add(q, mul(d, rl / 4.0));
                        pen.stem(&[q, nq], &LEAF);
                        for sg in [-1.0f32, 1.0] {
                            let sa = la + sg * 1.1;
                            pen.leaf(nq, [sa.cos(), sa.sin(), 0.1], 1.2 + 0.3 * (3 - j) as f32 * 0.4, 0.9, 0.5, &LEAF, (u * 40 + k * 8 + j * 2) as u32 + (sg > 0.0) as u32);
                        }
                        q = nq;
                    }
                    pen.leaf(q, [la.cos(), la.sin(), -0.3], 2.0, 1.2, 0.6, &LEAF, (u * 40 + k * 8 + 9) as u32);
                }
                // a truss: a branching cluster of small fruit (cherry-tomato style) on every unit once the plant
                // fruits, flowers on the youngest, ripening green to red from the lowest truss up
                if u + 1 < units || a > 0.85 {
                    let ripe = ((a - 0.5) * 4.0 - u as f32 * 0.2).clamp(0.0, 1.0);
                    let ta = lean + PI + (u as f32) * 0.9;
                    let count = 6 + h_(u, 12) as usize % 4;
                    // the truss stalk the fruit hang from
                    let end = 3.5 + count as f32 * 0.45;
                    pen.stem(&[next, add(next, [ta.cos() * 2.0, ta.sin() * 2.0, 0.8]), add(next, [ta.cos() * end, ta.sin() * end, 0.6 - count as f32 * 0.35])], &LEAF);
                    for f in 0..count {
                        // fruit hang off a zigzag stalk, alternating sides, each a little lower
                        let along = 3.5 + f as f32 * 0.45;
                        let fa = ta + if f % 2 == 0 { 0.55 } else { -0.55 };
                        let fp = add(next, [ta.cos() * along + fa.cos() * 0.9, ta.sin() * along + fa.sin() * 0.9, 0.5 - f as f32 * 0.35]);
                        if a > 0.5 {
                            let r = ripe - f as f32 * 0.08;
                            let ramp = if r > 0.5 {
                                [[130, 20, 30], [210, 40, 40], [250, 90, 70], [255, 190, 170]]
                            } else if r > 0.25 {
                                [[150, 70, 20], [226, 120, 40], [250, 170, 70], [255, 220, 150]]
                            } else {
                                [[60, 110, 40], [100, 160, 50], [160, 200, 80], [220, 240, 150]]
                            };
                            fruit.push((fp, ramp));
                        } else {
                            flowers.push(fp);
                        }
                    }
                }
                p = next;
            }
            // the fruit hang in front of the leaves round them, so they are drawn last
            for (fp, ramp) in &fruit {
                pen.ball(*fp, [0.8, 0.8, 0.8], ramp, 0.0);
            }
            for fp in &flowers {
                pen.put(*fp, [250, 220, 60]);
            }
        }
        Kind::Moss => {
            // a colony (Eden growth): from a few spores, each round a bare cell next to moss is taken with a chance
            // set by how moist it is, so the colony creeps out in lobes along the damp. A cell's shoots stand taller
            // the longer it has been there, and neighbours lean together into cushions (the height field is
            // smoothed), shaded by their slope. Old cushions raise spore capsules on red setae.
            let n = 24usize;
            let mut when = vec![f32::MAX; n * n];
            let moist = |x: usize, y: usize| {
                let v = (crate::grow::hash(x as i32 / 4, y as i32 / 4, seed as i32 + 5) % 100) as f32 * 0.6
                    + (crate::grow::hash(x as i32 / 2, y as i32 / 2, seed as i32 + 9) % 100) as f32 * 0.4;
                v / 100.0
            };
            for sp in 0..2 {
                let (x, y) = (9 + h_(sp, 8) as usize % 6, 9 + h_(sp, 9) as usize % 6);
                when[y * n + x] = 0.0;
            }
            let rounds = 30;
            for round in 1..=rounds {
                let t = round as f32 / rounds as f32;
                if t > a {
                    break;
                }
                let prev = when.clone();
                for y in 1..n - 1 {
                    for x in 1..n - 1 {
                        if prev[y * n + x] < f32::MAX {
                            continue;
                        }
                        let near = [(0i32, 1i32), (1, 0), (0, -1), (-1, 0)]
                            .iter()
                            .filter(|(dx, dy)| prev[(y as i32 + dy) as usize * n + (x as i32 + dx) as usize] < t)
                            .count();
                        if near > 0 && rng.f() < moist(x, y) * moist(x, y) * (0.35 + 0.2 * near as f32) {
                            when[y * n + x] = t;
                        }
                    }
                }
            }
            let mut ht = vec![0.0f32; n * n];
            for k in 0..n * n {
                if when[k] < f32::MAX {
                    ht[k] = 0.8 + ((a - when[k]) * 7.0).min(3.2);
                }
            }
            for _ in 0..2 {
                let prev = ht.clone();
                for y in 1..n - 1 {
                    for x in 1..n - 1 {
                        if when[y * n + x] == f32::MAX {
                            continue;
                        }
                        let sum: f32 = [(0i32, 0i32), (0, 1), (1, 0), (0, -1), (-1, 0)].iter().map(|(dx, dy)| prev[(y as i32 + dy) as usize * n + (x as i32 + dx) as usize]).sum();
                        ht[y * n + x] = sum / 5.0 + 0.15;
                    }
                }
            }
            for y in 1..n - 1 {
                for x in 1..n - 1 {
                    let k = y * n + x;
                    if when[k] == f32::MAX {
                        continue;
                    }
                    let hh = ht[k].max(0.6);
                    let nrm = unit([(ht[k - 1] - ht[k + 1]) * 0.9, (ht[k - n] - ht[k + n]) * 0.9, 1.0]);
                    let speck = (hash(x as i32, y as i32, 3) % 100) as f32 / 100.0;
                    let t = 0.08 + 0.8 * (dot(nrm, LIGHT) * 0.5 + 0.5).powf(1.5) + (speck - 0.5) * 0.22;
                    let top = hh.round().max(1.0) as i32;
                    for z in 0..top {
                        let tz = if z + 1 == top { t } else { t * 0.6 };
                        pen.s.set_lit(z, x as i32, y as i32, &MOSS, nrm, tz);
                    }
                    if a > 0.7 && (a - when[k]) > 0.45 && hash(x as i32, y as i32, 11) % 100 < 6 {
                        let lean = if hash(x as i32, y as i32, 12) % 2 == 0 { 1 } else { -1 };
                        pen.s.set(top, x as i32, y as i32, [160, 60, 40]);
                        pen.s.set(top + 1, x as i32, y as i32, [190, 80, 50]);
                        pen.s.set(top + 2, x as i32 + lean, y as i32, [230, 150, 70]);
                    }
                }
            }
        }
    }
    let _ = lit([0.0, 0.0, 1.0]);
    sheet
}
