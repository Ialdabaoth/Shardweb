//! Insects: specks of a few px flown over the land, for the look of a living meadow (Heph 2026-12-17: bees,
//! butterflies, fireflies and dragonflies first; SoM meets a playable Ghibli film).
//!
//! Each bug follows its own path, worked out from its home and the time: a bee from flower to flower, a butterfly
//! in loose loops over its patch, a firefly drifting low and blinking in step with its neighbours, a dragonfly
//! darting and hanging over water. On top of the path it carries an offset with a velocity. Whatever comes near
//! (a walker, a hunting dragonfly) pushes that offset away (scatter) or, for bees near their flowers, pulls it into
//! a ring round the intruder's head (swarm); a damped spring pulls it back to zero, so once the trouble has gone
//! the bug rubberbands back onto its path. Nothing else is kept per bug.

use susuki::scene::{Motion, Object, Scene};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Bee,
    Butterfly,
    Firefly,
    Dragonfly,
}

/// How a kind flies and reacts.
struct Habit {
    id: &'static str,
    /// Paints to pick from (the object's paints), the lit paint for a firefly.
    paints: u32,
    /// Px a second along its path.
    speed: f32,
    /// Slices above the ground it keeps to, low and high.
    alt: (f32, f32),
    /// Px within which something makes it react, and how hard (px/s/s at the closest).
    fear: f32,
    push: f32,
    /// Spring and damping pulling the offset back to the path.
    spring: f32,
    damp: f32,
    swarms: bool,
}

/// Seconds for a bug's alarm to die away to a third.
const STIR_FADE: f32 = 1.6;

const HABITS: [Habit; 4] = [
    Habit { id: "bug-bee", paints: 1, speed: 64.0, alt: (4.0, 11.0), fear: 30.0, push: 900.0, spring: 5.0, damp: 3.4, swarms: true },
    Habit { id: "bug-butterfly", paints: 4, speed: 14.0, alt: (8.0, 22.0), fear: 26.0, push: 700.0, spring: 2.2, damp: 2.0, swarms: false },
    Habit { id: "bug-firefly", paints: 1, speed: 4.0, alt: (4.0, 16.0), fear: 22.0, push: 500.0, spring: 1.6, damp: 1.8, swarms: false },
    Habit { id: "bug-dragonfly", paints: 2, speed: 150.0, alt: (12.0, 18.0), fear: 24.0, push: 1600.0, spring: 14.0, damp: 7.0, swarms: false },
];

pub struct Bug {
    pub kind: Kind,
    obj: usize,
    home: [f32; 2],
    seed: u32,
    /// Bees and dragonflies: the leg they are on (from, to, when it started, how long the flight, how long the stop).
    leg: ([f32; 2], [f32; 2], f32, f32, f32),
    legs: u32,
    /// Fireflies: where in its blink (radians) and its own pace.
    blink: f32,
    pace: f32,
    off: [f32; 3],
    vel: [f32; 3],
    /// Its own clock along the path: it runs at up to twice the pace while the bug is disturbed (`stir` 0..1,
    /// which dies away over a couple of seconds), so a startled bug hurries on, as a real one does.
    clock: f32,
    stir: f32,
    /// Last place (x, y, slices up), for heading and for the others to see.
    pub at: [f32; 3],
}

pub struct Insects {
    pub bugs: Vec<Bug>,
    flowers: Vec<[f32; 2]>,
    water: Vec<[f32; 2]>,
    spacing: f32,
    t: f32,
}

fn hash(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x8da6_b343) ^ b.wrapping_mul(0xd816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

impl Insects {
    /// Bugs round `centre`: bees and butterflies where the flowers are, fireflies over grass near water,
    /// dragonflies over the water. `flowers` and `water` are places in the world; `ground(x, y)` the height
    /// one stands at (slices). Objects are added to `objects` (Motion::Free).
    pub fn new(
        assets: &susuki::assets::Assets, objects: &mut Vec<Object>, flowers: Vec<[f32; 2]>, water: Vec<[f32; 2]>, centre: [f32; 2], counts: [usize; 4],
        spacing: f32,
    ) -> Insects {
        let mut bugs = Vec::new();
        let near = |list: &Vec<[f32; 2]>, k: u32| -> [f32; 2] {
            if list.is_empty() {
                return centre;
            }
            list[(hash(k, 77) * list.len() as f32) as usize % list.len()]
        };
        for (ki, &count) in counts.iter().enumerate() {
            let kind = [Kind::Bee, Kind::Butterfly, Kind::Firefly, Kind::Dragonfly][ki];
            let habit = &HABITS[ki];
            let Some(def) = assets.def(habit.id) else { continue };
            for n in 0..count {
                let seed = (ki as u32 + 1) * 1000 + n as u32;
                let home = match kind {
                    Kind::Bee | Kind::Butterfly => near(&flowers, seed),
                    Kind::Dragonfly => near(&water, seed),
                    Kind::Firefly => {
                        // over the grass by the water's edge, spread about
                        let w = near(&water, seed);
                        let a = hash(seed, 3) * std::f32::consts::TAU;
                        let r = 8.0 + 30.0 * hash(seed, 4);
                        [w[0] + a.cos() * r, w[1] + a.sin() * r]
                    }
                };
                let paint = (hash(seed, 9) * habit.paints as f32) as usize % habit.paints as usize;
                objects.push(Object { tall: 1.0,
                    def, paint, pos: home, turn: 0.0, alt: 0.0, phase: hash(seed, 5) * 3.0, motion: Motion::Free, sway: Some(0.0),
                    flash: 0.0, solid: None, scale: susuki::app::var("BUG_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0),
                });
                bugs.push(Bug {
                    kind, obj: objects.len() - 1, home, seed, leg: (home, home, 0.0, 0.0, 0.0), legs: 0, blink: hash(seed, 6) * 6.283,
                    pace: 6.283 / (2.0 + 0.5 * hash(seed, 7)), off: [0.0; 3], vel: [0.0; 3], clock: 0.0, stir: 0.0, at: [home[0], home[1], 0.0],
                });
            }
        }
        Insects { bugs, flowers, water, spacing, t: 0.0 }
    }

    /// The next stop for a bee (a flower near its home) or a dragonfly (a place over the water near its home).
    fn next_stop(&self, b: &Bug) -> [f32; 2] {
        let list = if b.kind == Kind::Bee { &self.flowers } else { &self.water };
        let reach = if b.kind == Kind::Bee { 34.0 } else { 30.0 };
        let mut pick = b.home;
        for k in 0..12u32 {
            let c = list[(hash(b.seed, b.legs * 31 + k) * list.len() as f32) as usize % list.len()];
            if dist(c, b.home) < reach && dist(c, b.leg.1) > 3.0 {
                pick = c;
                break;
            }
        }
        if b.kind == Kind::Dragonfly {
            pick = [pick[0] + (hash(b.seed, b.legs * 5 + 1) - 0.5) * 8.0, pick[1] + (hash(b.seed, b.legs * 5 + 2) - 0.5) * 8.0];
        }
        pick
    }

    /// Where a bug's path has it now: place, slices up.
    fn path(&mut self, i: usize) -> ([f32; 2], f32) {
        let t = self.bugs[i].clock;
        let b = &self.bugs[i];
        let h = &HABITS[b.kind as usize];
        let s = b.seed as f32;
        let alt_mid = (h.alt.0 + h.alt.1) * 0.5;
        let alt_amp = (h.alt.1 - h.alt.0) * 0.5;
        match b.kind {
            Kind::Bee | Kind::Dragonfly => {
                if self.flowers.is_empty() && b.kind == Kind::Bee || self.water.is_empty() && b.kind == Kind::Dragonfly {
                    return (b.home, alt_mid);
                }
                // a new leg when the last one (flight and stop) is over
                if t >= b.leg.2 + b.leg.3 + b.leg.4 {
                    let to = self.next_stop(&self.bugs[i]);
                    let b = &mut self.bugs[i];
                    let from = b.leg.1;
                    let fly = dist(from, to) / h.speed;
                    let stop = if b.kind == Kind::Bee { 0.5 + 1.2 * hash(b.seed, b.legs * 7 + 3) } else { 0.4 + 1.4 * hash(b.seed, b.legs * 7 + 3) };
                    b.leg = (from, to, t, fly, stop);
                    b.legs += 1;
                }
                let b = &self.bugs[i];
                let (from, to, start, fly, _) = b.leg;
                let u = ((t - start) / fly.max(1e-3)).clamp(0.0, 1.0);
                if u < 1.0 {
                    // flying: a bee bumbles on a slight curve and rises between flowers; a dragonfly goes straight
                    let e = if b.kind == Kind::Dragonfly { 1.0 - (1.0 - u).powi(3) } else { u * u * (3.0 - 2.0 * u) };
                    let d = [to[0] - from[0], to[1] - from[1]];
                    let bow = if b.kind == Kind::Bee { (u * std::f32::consts::PI).sin() * 3.0 * (hash(b.seed, b.legs) - 0.5) * 2.0 } else { 0.0 };
                    let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-3);
                    let p = [from[0] + d[0] * e - d[1] / len * bow, from[1] + d[1] * e + d[0] / len * bow];
                    let up = if b.kind == Kind::Bee { h.alt.0 + 2.0 + (h.alt.1 - h.alt.0) * (u * std::f32::consts::PI).sin() } else { alt_mid + alt_amp * 0.3 * (t * 2.0 + s).sin() };
                    (p, up)
                } else {
                    // stopped: a bee works the flower, a dragonfly hangs in the air, both trembling a little
                    let j = [(t * 13.0 + s).sin() * 0.6, (t * 11.0 + s * 1.7).cos() * 0.6];
                    let up = if b.kind == Kind::Bee { h.alt.0 } else { alt_mid + (t * 3.0 + s).sin() * 0.6 };
                    ([to[0] + j[0], to[1] + j[1]], up)
                }
            }
            Kind::Butterfly => {
                // loose loops over the patch, never quite repeating, with the bob of each wingbeat
                let r = 12.0 + 6.0 * hash(b.seed, 11);
                let (a1, a2) = (0.11 + 0.05 * hash(b.seed, 12), 0.17 + 0.07 * hash(b.seed, 13));
                let p = [
                    b.home[0] + r * (t * a1 * 6.283 + s).sin() + 4.0 * (t * 0.53 + s * 2.0).sin(),
                    b.home[1] + r * 0.8 * (t * a2 * 6.283 + s * 1.3).sin() + 4.0 * (t * 0.41 + s).cos(),
                ];
                (p, alt_mid + alt_amp * 0.7 * (t * 0.35 + s).sin() + 1.5 * (t * 9.0 + s).sin().abs())
            }
            Kind::Firefly => {
                let p = [
                    b.home[0] + 9.0 * (t * 0.11 * 6.283 + s).sin() + 4.0 * (t * 0.07 * 6.283 + s * 3.0).sin(),
                    b.home[1] + 7.0 * (t * 0.08 * 6.283 + s * 1.9).cos() + 4.0 * (t * 0.13 * 6.283 + s).sin(),
                ];
                (p, alt_mid + alt_amp * 0.8 * (t * 0.3 + s).sin())
            }
        }
    }

    /// Moves every bug on by `dt`. `mobs`: places of creatures they react to (walkers). `night`: fireflies are out.
    pub fn update(&mut self, scene: &mut Scene, mobs: &[[f32; 2]], ground: &dyn Fn(f32, f32) -> f32, night: bool, dt: f32) {
        self.t += dt;
        let dt = dt.min(0.05);
        // fireflies blink in step with those near them: each is pulled toward its neighbours' phase
        let n = self.bugs.len();
        let mut pull = vec![0f32; n];
        for i in 0..n {
            if self.bugs[i].kind != Kind::Firefly {
                continue;
            }
            let (mut sum, mut k) = (0.0, 0);
            for j in 0..n {
                if i != j && self.bugs[j].kind == Kind::Firefly {
                    let a = &self.bugs[i].at;
                    let b = &self.bugs[j].at;
                    if (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) < 30.0 * 30.0 {
                        sum += (self.bugs[j].blink - self.bugs[i].blink).sin();
                        k += 1;
                    }
                }
            }
            pull[i] = if k > 0 { 1.4 * sum / k as f32 } else { 0.0 };
        }
        // hunting dragonflies frighten the small ones as a walker does
        let hunters: Vec<[f32; 2]> = self.bugs.iter().filter(|b| b.kind == Kind::Dragonfly).map(|b| [b.at[0], b.at[1]]).collect();
        for i in 0..n {
            {
                let b = &mut self.bugs[i];
                b.stir *= (-dt / STIR_FADE).exp();
                b.clock += dt * (1.0 + b.stir);
            }
            let (p, up) = self.path(i);
            let spacing = self.spacing;
            let b = &mut self.bugs[i];
            let h = &HABITS[b.kind as usize];
            let here = [p[0] + b.off[0], p[1] + b.off[1], up + b.off[2]];
            let mut f = [-h.spring * b.off[0] - h.damp * b.vel[0], -h.spring * b.off[1] - h.damp * b.vel[1], -h.spring * b.off[2] - h.damp * b.vel[2]];
            let small = matches!(b.kind, Kind::Bee | Kind::Butterfly);
            let all = mobs.iter().map(|m| (*m, true)).chain(hunters.iter().filter(|_| small).map(|m| (*m, false)));
            for (m, walker) in all {
                let d = [here[0] - m[0], here[1] - m[1]];
                let r = (d[0] * d[0] + d[1] * d[1]).sqrt();
                if r >= h.fear || r < 1e-3 {
                    continue;
                }
                let near = 1.0 - r / h.fear;
                b.stir = b.stir.max((near * 2.5).min(1.0));
                if h.swarms && walker && dist(m, b.home) < 40.0 {
                    // bees round an intruder near their flowers: into a buzzing ring at head height
                    let a = self.t * 4.0 + b.seed as f32;
                    let target = [m[0] + a.cos() * 6.0, m[1] + a.sin() * 4.0, 24.0 + 3.0 * (a * 1.7).sin()];
                    for k in 0..3 {
                        f[k] += (target[k] - here[k]) * 26.0 * near.sqrt();
                    }
                } else {
                    // away, and up, the harder the closer
                    f[0] += d[0] / r * h.push * near;
                    f[1] += d[1] / r * h.push * near;
                    f[2] += h.push * 0.25 * near;
                }
            }
            for k in 0..3 {
                b.vel[k] += f[k] * dt;
                b.off[k] += b.vel[k] * dt;
                b.off[k] = b.off[k].clamp(-70.0, 70.0);
            }
            let at = [p[0] + b.off[0], p[1] + b.off[1], (up + b.off[2]).max(1.0)];
            let o = &mut scene.objects[b.obj];
            let moved = [at[0] - b.at[0], at[1] - b.at[1]];
            if moved[0] * moved[0] + moved[1] * moved[1] > 0.01 && b.kind != Kind::Bee && b.kind != Kind::Firefly {
                o.turn = susuki::scene::facing(moved);
            }
            b.at = at;
            o.pos = [at[0], at[1]];
            o.alt = (ground(at[0], at[1]) + at[2]) * spacing;
            if b.kind == Kind::Firefly {
                b.blink = (b.blink + (b.pace * (1.0 + b.stir) + pull[i]) * dt) % std::f32::consts::TAU;
                // a short flash at the top of each turn, and only by night: by day they sit in the grass, unseen
                o.paint = (night && b.blink.sin() > 0.86) as usize;
                if !night {
                    o.pos = [-4000.0, -4000.0];
                }
            }
        }
    }

    /// For the report: how far, on average, the bugs are off their paths now (px).
    pub fn displaced(&self) -> f32 {
        let n = self.bugs.len().max(1) as f32;
        self.bugs.iter().map(|b| (b.off[0] * b.off[0] + b.off[1] * b.off[1]).sqrt()).sum::<f32>() / n
    }
}
