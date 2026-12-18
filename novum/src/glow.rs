//! The light grid: light that is in the world, not in a list of lamps. A coarse grid of cells follows the camera.
//! Everything that glows (an object whose paint has emissive colours, and every `Scene::lights` lamp) pours its
//! colour into the cell it is in; each frame the light steps from cell to cell, losing a little with every px
//! it travels, and is held back by cells that have ground or a solid thing in them. The light pass reads the
//! grid for every pixel (shaders/light.wgsl, `grid_at`). It is for the picture only: nothing in a game's rules
//! may read it.
//!
//! A cell's level is, per colour channel, how many px further that light still reaches (the brightest a cell can
//! be is `TOP`). A level spreads to a neighbour as itself, less the px between the cells, times what the cell it
//! leaves lets through; a cell takes the largest of what reaches it. So one emitter lights a ball of its own
//! reach, a hundred together do not blow out, and with the emitter gone the light dies in a few frames.

use crate::assets::Assets;
use crate::scene::{Camera, Scene};

/// Cells a side.
pub const N: usize = 128;
/// Cells high.
pub const LAYERS: usize = 12;
/// World px a cell is across.
pub const CELL: f32 = 4.0;
/// Slices a cell is high.
pub const LAYER: f32 = 8.0;
/// The level stored as 255 in the picture the shader reads: the furthest, in px, any light reaches.
pub const TOP: f32 = 128.0;


pub struct LightGrid {
    /// The world cell of this grid's corner, and the layer its lowest cells are.
    origin: [i32; 3],
    level: Vec<[f32; 3]>,
    next: Vec<[f32; 3]>,
    /// What each cell pours in this frame.
    inject: Vec<[f32; 3]>,
    /// How much of the light in a cell goes on out of it, 0..1.
    pass: Vec<f32>,
    /// The box of cells that hold any light (lo, hi inclusive), so dark frames cost nothing.
    lit: Option<([usize; 3], [usize; 3])>,
    /// The cells poured into this frame.
    poured: Vec<usize>,
    /// The box `bytes` shows light in.
    drawn: Option<([usize; 3], [usize; 3])>,
    frame: u64,
    /// The frame the blockers were last read at.
    blocked_at: Option<u64>,
    /// Whether the last `step` touched `bytes`.
    pub changed: bool,
    /// The grid as the shader reads it: `LAYERS` pictures of `N` x `N` side by side, rgba.
    pub bytes: Vec<u8>,
}

impl Default for LightGrid {
    fn default() -> Self {
        Self::new()
    }
}

fn at(x: usize, y: usize, z: usize) -> usize {
    (z * N + y) * N + x
}

impl LightGrid {
    pub fn new() -> LightGrid {
        let cells = N * N * LAYERS;
        LightGrid { origin: [0, 0, 0], level: vec![[0.0; 3]; cells], next: vec![[0.0; 3]; cells], inject: vec![[0.0; 3]; cells], pass: vec![1.0; cells], lit: None, poured: Vec::new(), drawn: None, frame: 0, blocked_at: None, changed: true, bytes: vec![0; cells * 4] }
    }

    /// For `Globals::grid`: the world px of the corner, the slice its lowest cells start at, 1.
    pub fn globals(&self) -> [f32; 4] {
        [self.origin[0] as f32 * CELL, self.origin[1] as f32 * CELL, self.origin[2] as f32 * LAYER, 1.0]
    }

    /// The cell a world point (px, px, slices) is in, if it is in the grid.
    fn cell(&self, p: [f32; 3]) -> Option<[usize; 3]> {
        let c = [(p[0] / CELL).floor() as i32 - self.origin[0], (p[1] / CELL).floor() as i32 - self.origin[1], (p[2] / LAYER).floor() as i32 - self.origin[2]];
        (c[0] >= 0 && c[1] >= 0 && c[2] >= 0 && c[0] < N as i32 && c[1] < N as i32 && c[2] < LAYERS as i32).then_some([c[0] as usize, c[1] as usize, c[2] as usize])
    }

    /// Light of this colour (0..1 a channel) reaching `reach` px, poured in at a world point. Several in one cell
    /// add as energies do, so a crowd of sparks reaches further than one, but not without end.
    fn pour(&mut self, p: [f32; 3], colour: [f32; 3], reach: f32) {
        if let Some(c) = self.cell(p) {
            if c[0] == 0 || c[1] == 0 || c[2] == 0 || c[0] == N - 1 || c[1] == N - 1 || c[2] == LAYERS - 1 {
                return;
            }
            let i = at(c[0], c[1], c[2]);
            if self.inject[i] == [0.0; 3] {
                self.poured.push(i);
            }
            for k in 0..3 {
                let v = colour[k].clamp(0.0, 1.0) * reach;
                self.inject[i][k] = (self.inject[i][k] * self.inject[i][k] + v * v).sqrt().min(TOP);
            }
        }
    }

    /// One frame: the grid follows the camera, what glows is read from the scene (and, now and then, what
    /// blocks), the light spreads, and `bytes` is brought up to date (`changed` says whether it was touched).
    /// `spacing`: screen px a slice (an object's `alt` is in those). A frame with no light anywhere costs a walk
    /// through the scene's objects and nothing more.
    pub fn step(&mut self, assets: &Assets, scene: &Scene, cam: &Camera, spacing: f32) {
        let spacing = spacing.max(0.25);
        let clock = web_time::Instant::now();
        let mut marks = [0f32; 4];
        self.changed = false;
        self.frame += 1;
        let ground = |x: f32, y: f32| -> f32 {
            match &scene.terrain {
                Some(t) => {
                    let (cx, cy) = ((x / t.cell).floor(), (y / t.cell).floor());
                    if cx < 0.0 || cy < 0.0 || cx >= t.cols as f32 || cy >= t.rows as f32 {
                        return -1000.0;
                    }
                    let h = t.height[(cy as u32 * t.cols + cx as u32) as usize];
                    if h[0] <= 0.0 { -1000.0 } else { h[0].max(h[1]) }
                }
                None => 0.0,
            }
        };
        // follow the camera: the grid's middle under the picture's, its floor a few layers under the ground there
        let floor = ground(cam.center[0], cam.center[1]);
        let floor = if floor < -500.0 { 0.0 } else { floor };
        let want = [(cam.center[0] / CELL).floor() as i32 - N as i32 / 2, (cam.center[1] / CELL).floor() as i32 - N as i32 / 2, (floor / LAYER).floor() as i32 - 4];
        // (a layer up or down only when the ground has moved well away, or the grid would hop on every bump)
        let want = [want[0], want[1], if (want[2] - self.origin[2]).abs() >= 2 { want[2] } else { self.origin[2] }];
        let moved = want != self.origin;
        if moved {
            let d = [want[0] - self.origin[0], want[1] - self.origin[1], want[2] - self.origin[2]];
            if self.lit.is_some() {
                self.next.iter_mut().for_each(|c| *c = [0.0; 3]);
                for z in 0..LAYERS as i32 {
                    for y in 0..N as i32 {
                        for x in 0..N as i32 {
                            let (sx, sy, sz) = (x + d[0], y + d[1], z + d[2]);
                            if sx >= 0 && sy >= 0 && sz >= 0 && sx < N as i32 && sy < N as i32 && sz < LAYERS as i32 {
                                self.next[at(x as usize, y as usize, z as usize)] = self.level[at(sx as usize, sy as usize, sz as usize)];
                            }
                        }
                    }
                }
                std::mem::swap(&mut self.level, &mut self.next);
                self.lit = Some(([1; 3], [N - 2, N - 2, LAYERS - 2]));
            }
            self.origin = want;
            self.blocked_at = None;
        }
        marks[0] = clock.elapsed().as_secs_f32() * 1000.0;
        // what glows this frame
        for &i in &self.poured {
            self.inject[i] = [0.0; 3];
        }
        self.poured.clear();
        let (lo, hi) = ([self.origin[0] as f32 * CELL, self.origin[1] as f32 * CELL], [(self.origin[0] + N as i32) as f32 * CELL, (self.origin[1] + N as i32) as f32 * CELL]);
        for o in &scene.objects {
            if o.pos[0] < lo[0] || o.pos[1] < lo[1] || o.pos[0] >= hi[0] || o.pos[1] >= hi[1] {
                continue;
            }
            let def = &assets.defs[o.def];
            let Some(sheet) = def.paints.get(o.paint).and_then(|p| p.frames.first()) else { continue };
            if !sheet.glows() {
                continue;
            }
            // its light is its glowing pixels' colour, brightest channel taken to full; it reaches further the
            // more of them there are, and less far for a dull glow (an ember's red) than a white one
            let [r, g, b, n] = sheet.glow;
            let top = r.max(g).max(b).max(1.0);
            let bright = ((r * 0.3 + g * 0.5 + b * 0.2) / (n.max(1.0) * 255.0)).clamp(0.0, 1.0);
            let reach = (6.0 + 6.0 * n.sqrt() * o.scale).min(64.0) * (0.25 + 0.75 * bright);
            let tall = def.count as f32 * o.scale * o.tall;
            self.pour([o.pos[0], o.pos[1], o.alt / spacing + tall * 0.5 + LAYER * 0.5], [r / top, g / top, b / top], reach);
        }
        // the lamps a scene places by hand glow like anything else
        for l in &scene.lights {
            let h = ground(l.pos[0], l.pos[1]).max(0.0);
            self.pour([l.pos[0], l.pos[1], h + 14.0], l.colour, (l.radius * 0.85 * l.strength.clamp(0.0, 1.0)).min(TOP));
        }
        if self.poured.is_empty() && self.lit.is_none() {
            // dark, and it was dark: nothing to do
            return;
        }
        // what blocks: the ground, and whatever stands on it. It is read again when the grid has moved, and
        // twice a second for what has moved in it.
        if self.blocked_at.is_none_or(|f| self.frame - f >= 30) {
            self.blocked_at = Some(self.frame);
            self.pass.iter_mut().for_each(|p| *p = 1.0);
            for y in 0..N {
                for x in 0..N {
                    let top = ground((self.origin[0] as f32 + x as f32 + 0.5) * CELL, (self.origin[1] as f32 + y as f32 + 0.5) * CELL);
                    for z in 0..LAYERS {
                        let mid = (self.origin[2] as f32 + z as f32 + 0.5) * LAYER;
                        if mid >= top - 2.0 {
                            break;
                        }
                        self.pass[at(x, y, z)] = 0.0;
                    }
                }
            }
            for o in &scene.objects {
                if o.pos[0] < lo[0] || o.pos[1] < lo[1] || o.pos[0] >= hi[0] || o.pos[1] >= hi[1] {
                    continue;
                }
                let def = &assets.defs[o.def];
                let Some(sheet) = def.paints.get(o.paint).and_then(|p| p.frames.first()) else { continue };
                let base = o.alt / spacing;
                let tall = def.count as f32 * o.scale * o.tall;
                if sheet.glows() || tall < 12.0 {
                    continue;
                }
                // in each layer it stands in, a disc as wide as its slices there are full
                let z0 = ((base / LAYER).floor() as i32 - self.origin[2]).max(0);
                let z1 = (((base + tall) / LAYER).ceil() as i32 - self.origin[2]).min(LAYERS as i32);
                for z in z0..z1 {
                    let s0 = ((((self.origin[2] + z) as f32 * LAYER - base) / (o.scale * o.tall)).floor().max(0.0)) as usize;
                    let s1 = ((((self.origin[2] + z + 1) as f32 * LAYER - base) / (o.scale * o.tall)).ceil() as usize).min(sheet.fill.len());
                    if s0 >= s1 {
                        continue;
                    }
                    let mean = sheet.fill[s0..s1].iter().map(|&f| f as f32).sum::<f32>() / (s1 - s0) as f32;
                    let radius = (mean / std::f32::consts::PI).sqrt() * o.scale;
                    if radius < 2.5 {
                        // thinner than a cell (a trunk, a post): it takes its share of the one cell
                        if let Some(c) = self.cell([o.pos[0], o.pos[1], (self.origin[2] + z) as f32 * LAYER + 1.0]) {
                            self.pass[at(c[0], c[1], c[2])] *= 1.0 - (radius * radius * std::f32::consts::PI / (CELL * CELL)).min(0.8);
                        }
                        continue;
                    }
                    let reach = (radius / CELL).ceil() as i32;
                    let (cx, cy) = ((o.pos[0] / CELL).floor() as i32 - self.origin[0], (o.pos[1] / CELL).floor() as i32 - self.origin[1]);
                    for y in (cy - reach).max(0)..=(cy + reach).min(N as i32 - 1) {
                        for x in (cx - reach).max(0)..=(cx + reach).min(N as i32 - 1) {
                            let (dx, dy) = ((self.origin[0] + x) as f32 * CELL + CELL * 0.5 - o.pos[0], (self.origin[1] + y) as f32 * CELL + CELL * 0.5 - o.pos[1]);
                            if dx * dx + dy * dy < radius * radius {
                                // (leaves and loose stone let a little by)
                                let i = at(x as usize, y as usize, z as usize);
                                self.pass[i] = self.pass[i].min(0.3);
                            }
                        }
                    }
                }
            }
        }
        marks[1] = clock.elapsed().as_secs_f32() * 1000.0;
        // The box that can hold light after this frame: where it was, and round each cell poured into as far as
        // its light reaches. (The outermost cells of the grid stay dark, so the sweeps need no edge tests.)
        let mut bounds = self.lit;
        for &i in &self.poured {
            let (x, y, z) = (i % N, i / N % N, i / (N * N));
            let v = self.inject[i];
            let far = (v[0].max(v[1]).max(v[2]) / CELL).ceil() as usize + 1;
            let (a, b) = ([x.saturating_sub(far), y.saturating_sub(far), z.saturating_sub(far)], [x + far, y + far, z + far]);
            bounds = Some(match bounds {
                Some((p, q)) => ([p[0].min(a[0]), p[1].min(a[1]), p[2].min(a[2])], [q[0].max(b[0]), q[1].max(b[1]), q[2].max(b[2])]),
                None => (a, b),
            });
        }
        let Some((a, b)) = bounds else { return };
        let a = [a[0].max(1), a[1].max(1), a[2].max(1)];
        let b = [b[0].min(N - 2), b[1].min(N - 2), b[2].min(LAYERS - 2)];
        // Two sweeps through the box, there and back, in place: in each a cell takes the most that reaches it from
        // the nine neighbours the sweep has already passed (of its 18: six across a face, twelve across an edge,
        // so a pool of light is nearly round). Light crosses the whole box in a frame; nothing keeps its own
        // level, so with its source gone a light dies away over a few frames.
        let mut before = Vec::with_capacity(9);
        for dz in -1i32..=1 {
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let n = dx.abs() + dy.abs() + dz.abs();
                    let off = (dz * (N * N) as i32 + dy * N as i32 + dx) as isize;
                    if (n == 1 || n == 2) && off < 0 {
                        let d = ((dx as f32 * CELL).powi(2) + (dy as f32 * CELL).powi(2) + (dz as f32 * LAYER * 0.75).powi(2)).sqrt();
                        before.push((off, d));
                    }
                }
            }
        }
        let (level, pass, inject) = (&mut self.level, &self.pass, &self.inject);
        let mut visit = |i: usize, sign: isize| {
            let mut v = inject[i];
            for &(off, far) in &before {
                let j = (i as isize + off * sign) as usize;
                let through = pass[j];
                let from = level[j];
                if through <= 0.0 || from[0] + from[1] + from[2] <= 0.0 {
                    continue;
                }
                v[0] = v[0].max(from[0] * through - far);
                v[1] = v[1].max(from[1] * through - far);
                v[2] = v[2].max(from[2] * through - far);
            }
            level[i] = v;
        };
        for z in a[2]..=b[2] {
            for y in a[1]..=b[1] {
                for x in a[0]..=b[0] {
                    visit(at(x, y, z), 1);
                }
            }
        }
        for z in (a[2]..=b[2]).rev() {
            for y in (a[1]..=b[1]).rev() {
                for x in (a[0]..=b[0]).rev() {
                    visit(at(x, y, z), -1);
                }
            }
        }
        marks[2] = clock.elapsed().as_secs_f32() * 1000.0;
        // the picture, for the box and for what was lit last frame; and the box shrunk to what is still lit
        let (wa, wb) = match self.drawn {
            Some((p, q)) => ([p[0].min(a[0]), p[1].min(a[1]), p[2].min(a[2])], [q[0].max(b[0]), q[1].max(b[1]), q[2].max(b[2])]),
            None => (a, b),
        };
        let mut tight: Option<([usize; 3], [usize; 3])> = None;
        for z in wa[2]..=wb[2] {
            for y in wa[1]..=wb[1] {
                for x in wa[0]..=wb[0] {
                    let v = self.level[at(x, y, z)];
                    let d = (y * N * LAYERS + z * N + x) * 4;
                    for k in 0..3 {
                        self.bytes[d + k] = (v[k] / TOP * 255.0).clamp(0.0, 255.0) as u8;
                    }
                    if v[0].max(v[1]).max(v[2]) > 0.5 {
                        tight = Some(match tight {
                            Some((p, q)) => ([p[0].min(x), p[1].min(y), p[2].min(z)], [q[0].max(x), q[1].max(y), q[2].max(z)]),
                            None => ([x, y, z], [x, y, z]),
                        });
                    } else {
                        self.level[at(x, y, z)] = [0.0; 3];
                    }
                }
            }
        }
        self.lit = tight;
        self.drawn = tight;
        self.changed = true;
        marks[3] = clock.elapsed().as_secs_f32() * 1000.0;
        if crate::app::var("GLOW_TIME").is_ok() {
            eprintln!("GLOW shift {:.2} block+pour {:.2} spread {:.2} bytes {:.2} lit {:?}", marks[0], marks[1] - marks[0], marks[2] - marks[1], marks[3] - marks[2], self.lit.map(|(a, b)| (b[0] - a[0] + 1) * (b[1] - a[1] + 1) * (b[2] - a[2] + 1)));
        }
    }
}
