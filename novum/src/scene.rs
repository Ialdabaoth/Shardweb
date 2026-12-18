//! Objects in a world, and the per-frame job of turning the ones in view into slice instances.
//!
//! `emit_object` is the skill's `drawStack` without the drawing: it walks the body and its moving parts slice by
//! slice and writes one `Instance` for each. The GPU does the rest.

use crate::assets::{Assets, ObjectDef, Sheet, Solid};
use crate::effects::{Burst, Effects, Emitter};
use crate::render::{flash_flags, Instance, SpriteInstance, DEPTH_RANGE, FLAG_SCALED, FLAG_SHADOW, SPRITE_ADDITIVE, SPRITE_BLOB, SPRITE_GLOW};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

pub struct Camera {
    pub center: [f32; 2],
    pub angle: f32,
    /// Size of the low-res picture.
    pub view: [f32; 2],
    pub squash: f32,
    /// Whole px the finished picture is knocked aside this frame (`Scene::shake.offset` gives one); [0, 0] for a
    /// steady camera. The shaders add it after everything has snapped to pixels, so the ground, the objects and
    /// the sprites all move together and nothing else about the picture changes.
    pub shake: [f32; 2],
}

pub struct Options {
    /// Px each slice is raised above the one below.
    pub spacing: f32,
    /// Emit the top slice first. The picture is the same either way; the GPU can skip hidden pixels sooner.
    pub top_first: bool,
}

pub enum Motion {
    /// Stays where it is put. `Scene` keeps the still objects in a grid to find the ones in view, so one that is
    /// moved by hand afterwards needs `Scene::regrid`, or `Motion::Free` from the start.
    Still,
    /// Moved by whoever owns it (a game writing `pos` every frame): the scene does not move it, and looks at it
    /// every frame instead of trusting a grid.
    Free,
    /// Straight line at a constant speed, wrapping at the world's edges.
    Travel { vel: [f32; 2] },
    /// Back and forth along y between two points, turning round at each end.
    Patrol { x: f32, y0: f32, y1: f32, speed: f32, offset: f32 },
    /// Round a circle, facing the way it goes. `speed` is in turns of the circle a second.
    Circle { centre: [f32; 2], radius: f32, speed: f32 },
    /// Back and forth between two points at `speed` px a second, facing the way it goes. `offset` 0..2 is where
    /// in the round trip it starts.
    Pace { a: [f32; 2], b: [f32; 2], speed: f32, offset: f32 },
}

/// The wind every swaying object bends in. It blows along `dir` and comes in gusts that roll across the world.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Wind {
    /// Direction in the world. Any length; it is made length 1 on the way to the GPU.
    pub dir: [f32; 2],
    /// How far a full gust leans a swaying top over, 0 (no wind) to 1 (as far sideways as the object is tall).
    pub strength: f32,
    /// Px from one gust to the next.
    pub gust_len: f32,
    /// Px a second the gusts travel.
    pub gust_speed: f32,
}

impl Default for Wind {
    fn default() -> Self {
        Wind { dir: [1.0, 0.35], strength: 0.4, gust_len: 260.0, gust_speed: 110.0 }
    }
}

/// A light standing in the world: a lantern, a fire. Within `radius` px of it the ground, objects and characters
/// are taken back toward the colours they were painted, tinted by `colour`: it shows by night, hardly by day.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Light {
    pub pos: [f32; 2],
    pub radius: f32,
    /// 0..1 each; more overexposes.
    pub colour: [f32; 3],
    /// How bright it is at its middle: 0..1 by night. This is multiplied by the sky's `dark` (0.35 at sunset), so a
    /// light that should show in full before night needs `1.0 / dark`.
    pub strength: f32,
}

/// What the time of day does to the picture: every pixel (but a lamp's) is multiplied by `mul` and has `add`
/// (0..255) added; `dark` 0..1 is how much the lights count.
#[derive(Clone, Copy)]
pub struct Sky {
    pub mul: [f32; 3],
    pub add: [f32; 3],
    pub dark: f32,
}

impl Sky {
    /// The meadow's dusk: the low sun warms what it lights and the dark goes toward violet.
    pub const DUSK: Sky = Sky { mul: [1.08, 0.95, 0.80], add: [8.0, 2.0, 12.0], dark: 0.35 };

    /// The sky at a time of day: 0 midnight, 0.25 sunrise, 0.5 noon, 0.75 sunset.
    pub fn at(day: f32) -> Sky {
        const NIGHT: Sky = Sky { mul: [0.34, 0.42, 0.66], add: [3.0, 5.0, 18.0], dark: 1.0 };
        const DAWN: Sky = Sky { mul: [0.92, 0.80, 0.82], add: [12.0, 5.0, 12.0], dark: 0.45 };
        const NOON: Sky = Sky { mul: [1.0, 1.0, 0.97], add: [0.0, 0.0, 0.0], dark: 0.0 };
        const KEYS: [(f32, Sky); 8] = [(0.0, NIGHT), (0.20, NIGHT), (0.27, DAWN), (0.38, NOON), (0.62, NOON), (0.75, Sky::DUSK), (0.86, NIGHT), (1.0, NIGHT)];
        let t = day.rem_euclid(1.0);
        let n = KEYS.iter().position(|k| k.0 > t).unwrap_or(KEYS.len() - 1).max(1);
        let (a, b) = (KEYS[n - 1], KEYS[n]);
        let f = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        let f = f * f * (3.0 - 2.0 * f);
        let mix = |x: [f32; 3], y: [f32; 3]| [0, 1, 2].map(|i| x[i] + (y[i] - x[i]) * f);
        Sky { mul: mix(a.1.mul, b.1.mul), add: mix(a.1.add, b.1.add), dark: a.1.dark + (b.1.dark - a.1.dark) * f }
    }
}

/// A direction on the screen (x right, y down) as one in the world, for a camera turned by `angle`. The squash of the
/// ground is left out: up on the screen is straight away from the camera.
pub fn screen_to_world(v: [f32; 2], angle: f32) -> [f32; 2] {
    let (s, c) = angle.sin_cos();
    [v[0] * c + v[1] * s, -v[0] * s + v[1] * c]
}

/// Something swaying objects lean away from, such as a character walking through grass. Where something tall
/// hides a pusher, it turns see-through there, so give the player one even on bare ground.
#[derive(Clone, Copy)]
pub struct Pusher {
    pub pos: [f32; 2],
    /// Px from `pos` at which the push fades to nothing.
    pub radius: f32,
    /// Lean at `pos` itself: 1 pushes a top right over.
    pub strength: f32,
}

/// Ground with height, drawn per pixel (shaders/terrain.wgsl) under everything else: a grid of cells, each with its
/// ground's top and the surface of any water on it, in slices (0: no ground, the Void), and the colour ramps (numbers in
/// `Assets::ramps`) its top, its walls and its water are drawn in. Heights are smoothed between cell middles.
pub struct Terrain {
    pub cols: u32,
    pub rows: u32,
    /// Px of the world a cell is across.
    pub cell: f32,
    /// Per cell, row by row: top, water.
    pub height: Vec<[f32; 2]>,
    /// Per cell: ramp of the top, of the walls, of water, unused.
    pub cover: Vec<[u8; 4]>,
}

/// A plan of the world in cells (`cell` world px square, `cols` x `rows`, at most `SIGHT_MAX` a side), each
/// `[cap, state]`: state 0 hidden, 1 in sight, 2 remembered (drawn dim and flat); cap the highest slice drawn there
/// (255: no limit). A slice drawn over a cell is cut off above that cell's cap, so a wall can stand to the
/// ceiling on the far side and as a stub on the near side, and no roof hangs over the floor one stands on.
#[derive(Clone, Debug)]
pub struct Sight {
    pub cols: u32,
    pub rows: u32,
    pub cell: f32,
    pub cells: Vec<[u8; 2]>,
    /// 0..1: how much of what sight leaves out is still drawn, darkening (1 at the moment one steps in, so the
    /// world goes out over a moment and does not blink out).
    pub fade: f32,
}
pub const SIGHT_MAX: u32 = 1024;

/// See `Scene::cut`.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub pos: [f32; 2],
    /// Px above the ground (as `Object::alt` counts) above which slices are not drawn.
    pub height: f32,
}

pub struct Object {
    pub def: usize,
    pub paint: usize,
    pub pos: [f32; 2],
    pub turn: f32,
    /// Px above the ground.
    pub alt: f32,
    /// Added to the scene time, so identical objects do not move in step.
    pub phase: f32,
    pub motion: Motion,
    /// Bend in the wind, 0..1, instead of the amount its `ObjectDef` gives. `None` for nearly everything.
    pub sway: Option<f32>,
    /// Hit flash: 0 as painted, 1 all white (in 63 steps). Game code sets it and lets it fall back to 0.
    pub flash: f32,
    /// What cannot be walked through, instead of what its `ObjectDef` gives (`None` leaves it to the def).
    pub solid: Option<Solid>,
    /// Times its drawn size: 1 as painted. Anything else is drawn with every slice pixel that many screen px wide
    /// and the stack that many times as tall (slices are repeated to fill the gaps), and its solid part grows too.
    pub scale: f32,
    /// Times its drawn height only (width as painted): 1 as painted. Plants placed by seed vary it a little so a
    /// field of one kind is not all one height.
    pub tall: f32,
}

/// A flat sprite: a character (or anything else drawn as one upright picture) standing at a point on the ground.
/// A sheet that is `additive` or `glow` is drawn blended in the effects pass; any other is solid, lit, outlined
/// and has a blob shadow.
pub struct Sprite {
    /// Index into `Assets::sprites.sheets`.
    pub sheet: usize,
    /// Index into that sheet's `anims` (`SpriteSheet::anim(name)` finds it).
    pub anim: usize,
    pub pos: [f32; 2],
    /// Px above the ground.
    pub alt: f32,
    /// The way it faces, as for objects: 0 faces +y, `facing(dir)` gives the turn for a direction.
    pub turn: f32,
    /// Seconds into the animation. `Scene::update` advances it; set it to 0 when you change `anim`.
    pub time: f32,
    /// Hit flash, 0..1 toward white.
    pub flash: f32,
    pub scale: f32,
    /// Turn of the picture itself on screen, in radians: for effect sprites such as a slash arc.
    pub spin: f32,
    /// Multiplies the colour; the last byte is the opacity, which only effect sprites use.
    pub tint: [u8; 4],
    pub motion: Motion,
}

impl Sprite {
    pub fn new(sheet: usize, anim: usize, pos: [f32; 2], turn: f32) -> Sprite {
        Sprite { sheet, anim, pos, alt: 0.0, turn, time: 0.0, flash: 0.0, scale: 1.0, spin: 0.0, tint: [255; 4], motion: Motion::Still }
    }
}

/// Screen shake. `kick` it on a hit; it dies away by itself and `offset` is what the camera should use.
pub struct Shake {
    /// How far the picture is thrown about right now, in px.
    pub amount: f32,
    /// How fast that dies away: it falls to 1/e in `1 / decay` seconds.
    pub decay: f32,
    /// This frame's offset in whole px: put it in `Camera::shake`.
    pub offset: [f32; 2],
    /// The scene's clock at the last update.
    time: f32,
}

impl Shake {
    /// Shakes by up to `px` pixels. A smaller kick during a bigger shake changes nothing.
    pub fn kick(&mut self, px: f32) {
        if px > self.amount {
            // the offset too, at once: the frame that shows the hit is the one that should jump furthest
            self.amount = px;
            self.wobble();
        }
    }

    fn wobble(&mut self) {
        // two sines that never line up: jumps about without needing a random number
        self.offset = [round(self.amount * (self.time * 83.0).sin()), round(self.amount * (self.time * 97.0 + 1.3).sin())];
    }

    fn update(&mut self, time: f32, dt: f32) {
        self.amount *= (-self.decay * dt).exp();
        if self.amount < 0.5 {
            self.amount = 0.0;
        }
        self.time = time;
        self.wobble();
    }
}

/// City streets the ground shader draws: blocks of `block` px repeating every `pitch` px.
pub struct Streets {
    pub pitch: [f32; 2],
    pub block: [f32; 2],
}

/// The meadow the ground shader draws for the field scene (`meadow_at` in light.wgsl): a grass floor with bare
/// patches, a round yard of trodden earth and a path that runs south from it, swinging from side to side. The
/// functions here give the same shapes as the shader, so things can be planted to match the painted ground.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Meadow {
    /// Middle of the yard; the path leaves it southward (+y).
    pub yard: [f32; 2],
    pub yard_r: f32,
    /// Px the path swings either side of the yard's x, the px one whole swing takes, and half the path's width.
    pub swing: f32,
    pub swing_len: f32,
    pub half: f32,
    /// A stream that crosses the meadow from west to east; the path fords it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<Stream>,
}

/// Running water, drawn by the ground shader (`meadow_at`). It runs along `y`, swinging `swing` px either side
/// over every `swing_len` px, and is `half` px wide either side of its middle.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Stream {
    pub y: f32,
    pub swing: f32,
    pub swing_len: f32,
    pub half: f32,
}

impl Stream {
    /// Px from the water's edge: negative in the water.
    pub fn off(&self, p: [f32; 2]) -> f32 {
        (p[1] - (self.y + self.swing * (p[0] * 2.0 * PI / self.swing_len).sin())).abs() - self.half
    }
}

/// Rain and fog, each 0 (none) to 1. The light pass draws them over the picture.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct Weather {
    #[serde(default)]
    pub rain: f32,
    #[serde(default)]
    pub fog: f32,
}

/// How light and fog fade out: in a few steps, with their edges broken up by a pattern.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dither {
    pub pattern: Pattern,
    /// Steps of brightness from a light's middle to its edge: 2 to 16. Fewer looks more like a small palette.
    pub steps: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pattern {
    /// Random specks, fixed to the screen. Lamp halos on the ground stay smooth.
    Noise,
    /// An ordered 4 x 4 pattern (Bayer's), fixed to the ground.
    Fine,
    /// The same with 2 x 2: bolder, plainly a checkerboard.
    Coarse,
}

impl Default for Dither {
    fn default() -> Self {
        Dither { pattern: Pattern::Noise, steps: 6.0 }
    }
}

/// A number 0..1 for a whole-number place: the same integer arithmetic as `hash2` in light.wgsl.
pub fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65535.0
}

/// Smooth noise 0..1 that changes over about `cell` px: `vnoise` in light.wgsl.
pub fn vnoise(p: [f32; 2], cell: f32) -> f32 {
    let q = [p[0] / cell, p[1] / cell];
    let i = [q[0].floor(), q[1].floor()];
    let u = [0, 1].map(|k| {
        let f = q[k] - i[k];
        f * f * (3.0 - 2.0 * f)
    });
    let (x, y) = (i[0] as i32, i[1] as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(mix(hash2(x, y), hash2(x + 1, y), u[0]), mix(hash2(x, y + 1), hash2(x + 1, y + 1), u[0]), u[1])
}

impl Meadow {
    /// Where the middle of the path is at this y (south of the yard).
    pub fn path_x(&self, y: f32) -> f32 {
        let south = y - self.yard[1];
        self.yard[0] + self.swing * (south * 6.2832 / self.swing_len).sin() * ((south - 340.0) / 300.0).clamp(0.0, 1.0)
    }

    /// Px from the edge of the path or the yard: negative on them. (The painted edge is ragged by a few px.)
    pub fn off_path(&self, p: [f32; 2]) -> f32 {
        let yard = ((p[0] - self.yard[0]).powi(2) + (p[1] - self.yard[1]).powi(2)).sqrt() - self.yard_r;
        if p[1] > self.yard[1] { yard.min((p[0] - self.path_x(p[1])).abs() - self.half) } else { yard }
    }

    /// How bare the ground is at a place, 0..1: the shader paints earth instead of grass above 0.63.
    pub fn bare(p: [f32; 2]) -> f32 {
        let p = [p[0].floor(), p[1].floor()];
        vnoise(p, 190.0) * 0.65 + vnoise([p[0] + 311.0, p[1] + 97.0], 53.0) * 0.35
    }
}

pub struct Scene {
    pub objects: Vec<Object>,
    pub world: [f32; 2],
    pub streets: Option<Streets>,
    /// The field scene's ground; `None` everywhere else.
    pub meadow: Option<Meadow>,
    /// A colour for the whole picture that is not the time of day's: when set it is used in its place.
    pub grade: Option<Sky>,
    pub time: f32,
    /// The time of day, 0..1 (0 midnight, 0.5 noon): it colours the whole picture and brings the lights up at
    /// night. `None`: no time of day (a meadow then gets its dusk, anything else is left as painted).
    pub day: Option<f32>,
    /// Seconds a whole day takes; 0 and the time of day stands still.
    pub day_secs: f32,
    /// Lights standing in the world. Only the `render::MAX_LIGHTS` nearest the camera shine.
    pub lights: Vec<Light>,
    pub weather: Weather,
    pub dither: Dither,
    pub wind: Wind,
    /// Filled by whoever moves the things that push: clear it and push the current ones each frame.
    /// Only the first `render::MAX_PUSHERS` (16) reach the GPU.
    pub pushers: Vec<Pusher>,
    /// How high the ground is under each pusher, in px (same order; missing ones count as 0). The window that shows a
    /// body behind a tree or a wall is measured from there, so it stays on a body that stands on a hill.
    pub pusher_alt: Vec<f32>,
    /// A cutaway: within `radius` px of `pos` on the ground, nothing higher than `height` px is drawn, so whoever walks
    /// under a roof (a cave, a house) is seen inside. `None`: nothing is cut.
    pub cut: Option<Cut>,
    /// What can be seen from where the player stands (a cavern: only the hollow they are in). `None`: everything.
    /// Only what is drawn is limited: the sun's view and the lamps still see the whole world, so light comes in
    /// through a skylight and a hidden chamber still throws its shadow.
    pub sight: Option<Sight>,
    /// How much the lamps shine however light the sky is (0..1): by day they are lost in the daylight (0), but
    /// under rock there is no daylight to lose them in (a cavern sets 1 while one is inside).
    pub lamps_by_day: f32,
    /// The light grid (`glow::LightGrid`): when set, everything that glows lights what is near it and solid
    /// things block that light; `lights` pour into it too and are not drawn as lamps.
    pub glow: Option<Box<crate::glow::LightGrid>>,
    /// Ground with height under everything (see `Terrain`); the renderer is given it once, as the scene is made.
    pub terrain: Option<Terrain>,
    /// The sway test only: the object that `update` makes the one pusher follow.
    pub pusher_object: Option<usize>,
    /// Flat sprites: characters and anything else drawn as one upright picture.
    pub sprites: Vec<Sprite>,
    /// Particles and the emitters that make them.
    pub effects: Effects,
    pub shake: Shake,
    /// Where a still camera should look: the middle of the world, or of the action in a test scene.
    pub focus: [f32; 2],
    /// The sprite test only: the script that keeps setting off effects.
    show: Option<Show>,
    /// Where the still objects are, for `emit`. Built by `update` and again whenever objects were added or taken away.
    grid: Option<ObjectGrid>,
    /// Kept between frames so `emit` allocates nothing: the objects that may be in view.
    near: std::cell::RefCell<Vec<u32>>,
}

/// The still objects by square of the world, and the others in a list. `emit` asks only the squares the picture
/// can show, so a frame costs what is in view and not what is in the world.
struct ObjectGrid {
    /// Objects the grid was built for: a different number means it is stale.
    count: usize,
    cols: usize,
    rows: usize,
    /// `items[start[c]..start[c + 1]]` are the objects standing in square `c`.
    start: Vec<u32>,
    items: Vec<u32>,
    /// Objects that are not `Motion::Still`.
    movers: Vec<u32>,
    /// The largest `Object::scale` and the highest `Object::alt` of any object.
    scale: f32,
    alt: f32,
}

/// Px along one side of a square of the grid.
const SQUARE: f32 = 96.0;

impl ObjectGrid {
    fn new(objects: &[Object], world: [f32; 2]) -> ObjectGrid {
        let cols = ((world[0] / SQUARE).ceil() as usize).clamp(1, 1024);
        let rows = ((world[1] / SQUARE).ceil() as usize).clamp(1, 1024);
        let mut grid = ObjectGrid { count: objects.len(), cols, rows, start: vec![0; cols * rows + 1], items: Vec::new(), movers: Vec::new(), scale: 1.0, alt: 0.0 };
        let still = |o: &Object| matches!(o.motion, Motion::Still);
        for (n, o) in objects.iter().enumerate() {
            grid.scale = grid.scale.max(o.scale);
            grid.alt = grid.alt.max(o.alt);
            if still(o) {
                let c = grid.square(o.pos);
                grid.start[c + 1] += 1;
            } else {
                grid.movers.push(n as u32);
            }
        }
        for c in 0..cols * rows {
            grid.start[c + 1] += grid.start[c];
        }
        let mut next = grid.start.clone();
        grid.items = vec![0; grid.start[cols * rows] as usize];
        for (n, o) in objects.iter().enumerate().filter(|(_, o)| still(o)) {
            let c = grid.square(o.pos);
            grid.items[next[c] as usize] = n as u32;
            next[c] += 1;
        }
        grid
    }

    /// The square a place is in; places outside the world count as in the square at its edge.
    fn column(&self, x: f32) -> usize {
        ((x / SQUARE).floor().max(0.0) as usize).min(self.cols - 1)
    }
    fn row(&self, y: f32) -> usize {
        ((y / SQUARE).floor().max(0.0) as usize).min(self.rows - 1)
    }
    fn square(&self, at: [f32; 2]) -> usize {
        self.row(at[1]) * self.cols + self.column(at[0])
    }
}

/// The sprite test's script: where its stage is and which sprites and objects it plays with.
struct Show {
    origin: [f32; 2],
    /// Rounds played so far; one every `ROUND` seconds.
    rounds: usize,
    attacker: usize,
    victim: usize,
    /// Sheet indices of slash, spark, dust, petal, blood, hit (any may be missing).
    kinds: [Option<usize>; 6],
    /// Objects that flash white with every hit.
    flashing: Vec<usize>,
    /// The attacker's slash and the victim's hurt animations, then what each stands in between hits.
    fight: [usize; 2],
    idle: [usize; 2],
}
const ROUND: f32 = 0.5;

pub struct Rng(pub u64);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }
    pub fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn below(&mut self, n: usize) -> usize {
        self.next() as usize % n
    }
}

/// Turn that points an object's front (the bottom edge of its slices), or a sprite's face, along `dir`.
pub fn facing(dir: [f32; 2]) -> f32 {
    (-dir[0]).atan2(dir[1])
}

impl Scene {
    /// One object standing where the skill's viewer puts it, for comparing pictures.
    pub fn single(def: usize, pos: [f32; 2], turn: f32, time: f32) -> Scene {
        let objects = vec![Object { tall: 1.0, def, paint: 0, pos, turn, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 }];
        Scene { time, ..Scene::new(objects, [0.0, 0.0], None, Effects::default()) }
    }

    pub fn new(objects: Vec<Object>, world: [f32; 2], streets: Option<Streets>, effects: Effects) -> Scene {
        Scene {
            objects,
            world,
            streets,
            meadow: None,
            grade: None,
            time: 0.0,
            day: None,
            day_secs: 0.0,
            lights: Vec::new(),
            weather: Weather::default(),
            dither: Dither::default(),
            wind: Wind::default(),
            pushers: Vec::new(),
            pusher_alt: Vec::new(),
            cut: None,
            sight: None,
            lamps_by_day: 0.0,
            glow: None,
            terrain: None,
            pusher_object: None,
            sprites: Vec::new(),
            effects,
            shake: Shake { amount: 0.0, decay: 9.0, offset: [0.0, 0.0], time: 0.0 },
            focus: [world[0] * 0.5, world[1] * 0.5],
            show: None,
            grid: None,
            near: Default::default(),
        }
    }

    /// A stand-in for a field of grass until there is grass art: about `count` of the object called `id` (parked
    /// cars, say) on bare ground, every one swaying fully, and a walker (who does not sway) going round in a circle
    /// and pushing them aside.
    pub fn sway_test(assets: &Assets, id: &str, count: usize, seed: u64) -> Result<Scene, String> {
        let find = |id: &str| assets.def(id).ok_or_else(|| format!("the sway test needs an object called {id}"));
        let (car, walker) = (find(id)?, find("walker")?);
        let mut rng = Rng(seed.max(1));
        // in rows, all nose to tail and just clear of each other, so a lean is easy to see against the neighbours
        let step = [assets.defs[car].w as f32 + 8.0, assets.defs[car].h as f32 + 7.0];
        // 4:3, so a 960 x 540 picture (which shows 960 x 720 px of ground) sees a good share of it
        let rows = ((count as f32 * 0.75 * step[0] / step[1]).sqrt().round() as usize).max(1);
        let cols = count.div_ceil(rows).max(1);
        let world = [cols as f32 * step[0], rows as f32 * step[1]];
        let mut objects = Vec::new();
        for j in 0..rows {
            for i in 0..cols {
                objects.push(Object { tall: 1.0,
                    def: car,
                    paint: rng.below(assets.defs[car].paints.len()),
                    pos: [(i as f32 + 0.4 + rng.f() * 0.2) * step[0], (j as f32 + 0.4 + rng.f() * 0.2) * step[1]],
                    turn: rng.below(2) as f32 * PI,
                    alt: 0.0,
                    phase: 0.0,
                    motion: Motion::Still,
                    sway: Some(1.0),
                    flash: 0.0,
                    solid: None,
                    scale: 1.0,
                });
            }
        }
        let pusher_object = Some(objects.len());
        objects.push(Object { tall: 1.0,
            def: walker,
            paint: 0,
            pos: [0.0, 0.0],
            turn: 0.0,
            alt: 0.0,
            phase: 0.0,
            motion: Motion::Circle { centre: [world[0] * 0.5, world[1] * 0.5], radius: world[1].min(600.0) * 0.3, speed: 0.08 },
            sway: Some(0.0),
            flash: 0.0,
            solid: None,
            scale: 1.0,
        });
        let mut scene = Scene { pusher_object, ..Scene::new(objects, world, None, Effects::new(&assets.sprites)) };
        scene.update(0.0);
        Ok(scene)
    }

    /// A city of about `count` objects: blocks of apartments, traffic on the east-west streets, parked cars and
    /// patrolling walkers on the north-south streets, gunships and a few breakwaters overhead.
    pub fn city(assets: &Assets, count: usize, seed: u64) -> Result<Scene, String> {
        let find = |id: &str| assets.def(id).ok_or_else(|| format!("the city needs an object called {id}"));
        let (apartment, car, walker, gunship, breakwater) = (find("apartment")?, find("car")?, find("walker")?, find("gunship")?, find("breakwater")?);
        let mut rng = Rng(seed.max(1));
        let (pitch, block) = ([272.0f32, 220.0], [192.0f32, 148.0]);
        const PER_BLOCK: f32 = 25.0;   // 12 apartments, 8 moving cars, 3 parked cars, 2 walkers
        let n = ((count as f32 / (PER_BLOCK * 1.0104)).sqrt().round() as usize).max(1);
        let world = [n as f32 * pitch[0], n as f32 * pitch[1]];
        let mut objects = Vec::new();
        let paints = |def: usize| assets.defs[def].paints.len();

        for by in 0..n {
            for bx in 0..n {
                let (ox, oy) = (bx as f32 * pitch[0], by as f32 * pitch[1]);
                for j in 0..3 {
                    for i in 0..4 {
                        objects.push(Object { tall: 1.0,
                            def: apartment,
                            paint: rng.below(paints(apartment)),
                            pos: [ox + 30.0 + i as f32 * 44.0, oy + 30.0 + j as f32 * 44.0],
                            turn: rng.below(4) as f32 * PI / 2.0,
                            alt: 0.0,
                            phase: 0.0,
                            motion: Motion::Still,
                            sway: None,
                            flash: 0.0,
                            solid: None,
                            scale: 1.0,
                        });
                    }
                }
                // traffic: the lane nearer the block runs east, the other one west
                for lane in 0..2 {
                    let dir = if lane == 0 { 1.0 } else { -1.0 };
                    for i in 0..4 {
                        objects.push(Object { tall: 1.0,
                            def: car,
                            paint: rng.below(paints(car)),
                            pos: [ox + 20.0 + i as f32 * 68.0 + rng.f() * 14.0, oy + block[1] + 20.0 + lane as f32 * 32.0],
                            turn: facing([dir, 0.0]),
                            alt: 0.0,
                            phase: 0.0,
                            motion: Motion::Travel { vel: [dir * 46.0, 0.0] },
                            sway: None,
                            flash: 0.0,
                            solid: None,
                            scale: 1.0,
                        });
                    }
                }
                for i in 0..3 {
                    objects.push(Object { tall: 1.0,
                        def: car,
                        paint: rng.below(paints(car)),
                        pos: [ox + block[0] + 16.0, oy + 30.0 + i as f32 * 48.0 + rng.f() * 4.0],
                        turn: rng.below(2) as f32 * PI,
                        alt: 0.0,
                        phase: 0.0,
                        motion: Motion::Still,
                        sway: None,
                        flash: 0.0,
                        solid: None,
                        scale: 1.0,
                    });
                }
                for i in 0..2 {
                    objects.push(Object { tall: 1.0,
                        def: walker,
                        paint: rng.below(paints(walker)),
                        pos: [0.0, 0.0],
                        turn: 0.0,
                        alt: 0.0,
                        phase: rng.f() * 8.0,
                        motion: Motion::Patrol { x: ox + block[0] + 54.0, y0: oy + 26.0, y1: oy + block[1] - 26.0, speed: 14.0, offset: i as f32 + rng.f() * 0.6 },
                        sway: None,
                        flash: 0.0,
                        solid: None,
                        scale: 1.0,
                    });
                }
            }
        }
        let fly = |rng: &mut Rng, def: usize, alt: f32, speed: f32, dirs: &[[f32; 2]]| {
            let d = dirs[rng.below(dirs.len())];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
            Object { tall: 1.0,
                def,
                paint: rng.below(paints(def)),
                pos: [rng.f() * world[0], rng.f() * world[1]],
                turn: facing(d),
                alt,
                phase: rng.f() * 6.0,
                motion: Motion::Travel { vel: [d[0] / len * speed, d[1] / len * speed] },
                sway: None,
                flash: 0.0,
                solid: None,
                scale: 1.0,
            }
        };
        let ground = objects.len();
        for _ in 0..(ground / 100).max(1) {
            let speed = 30.0 + rng.f() * 20.0;
            let o = fly(&mut rng, gunship, 84.0, speed, &[[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0], [1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]]);
            objects.push(o);
        }
        for _ in 0..(ground / 2500).max(1) {
            let o = fly(&mut rng, breakwater, 170.0, 12.0, &[[1.0, 0.0], [-1.0, 0.0]]);
            objects.push(o);
        }
        let mut scene = Scene::new(objects, world, Some(Streets { pitch, block }), Effects::new(&assets.sprites));
        scene.update(0.0);
        Ok(scene)
    }

    /// The sky now: the time of day's if there is one, dusk over a meadow, otherwise none.
    pub fn sky(&self) -> Option<Sky> {
        if self.grade.is_some() {
            return self.grade;
        }
        match (self.day, &self.meadow) {
            (Some(day), _) => Some(Sky::at(day)),
            (None, Some(_)) => Some(Sky::DUSK),
            _ => None,
        }
    }

    /// Looks again at where the still objects stand. `update` does it by itself when objects were added or taken
    /// away; call it after moving one that is `Motion::Still`.
    pub fn regrid(&mut self) {
        self.grid = Some(ObjectGrid::new(&self.objects, self.world));
    }

    pub fn update(&mut self, dt: f32) {
        if self.grid.as_ref().is_none_or(|g| g.count != self.objects.len()) {
            self.regrid();
        }
        self.time += dt;
        if let (Some(day), true) = (self.day, self.day_secs > 0.0) {
            self.day = Some((day + dt / self.day_secs).rem_euclid(1.0));
        }
        let (world, time) = (self.world, self.time);
        for o in &mut self.objects {
            o.motion.step(&mut o.pos, &mut o.turn, world, time, dt);
        }
        for s in &mut self.sprites {
            s.time += dt;
            s.motion.step(&mut s.pos, &mut s.turn, world, time, dt);
        }
        self.play_show(dt);
        self.effects.update(dt);
        self.shake.update(time, dt);
        if let Some(o) = self.pusher_object.and_then(|i| self.objects.get(i)) {
            self.pushers.clear();
            self.pushers.push(Pusher { pos: o.pos, radius: 70.0, strength: 1.0 });
        }
    }

    /// How hard the wind blows at a place right now, 0 to 1 before its strength: the same gusts slices.wgsl bends
    /// the grass with.
    pub fn gust(&self, at: [f32; 2]) -> f32 {
        let w = &self.wind;
        let l = (w.dir[0] * w.dir[0] + w.dir[1] * w.dir[1]).sqrt().max(1e-6);
        let (dx, dy) = (w.dir[0] / l, w.dir[1] / l);
        let u = (at[0] * dx + at[1] * dy - self.time * w.gust_speed) / w.gust_len.max(1.0);
        let v = (at[1] * dx - at[0] * dy) / w.gust_len.max(1.0);
        let turn = std::f32::consts::TAU;
        (0.5 + 0.3 * (turn * (u + 0.12 * (3.7 * v).sin())).sin() + 0.2 * (turn * (2.3 * u + 0.6 * v) + 1.7).sin()).clamp(0.0, 1.0)
    }

    /// Writes the slices of every object in view into `out`. Returns how many objects were in view.
    pub fn emit(&self, assets: &Assets, cam: &Camera, opts: &Options, out: &mut Vec<Instance>) -> usize {
        out.clear();
        let (cc, cs) = (cam.angle.cos(), cam.angle.sin());
        let mut seen = 0;
        // Which objects to look at: all of them, or with a grid those in the squares the picture can show. The
        // picture's corners on the ground give a box in the world; it is widened by as far as any object can reach
        // into the picture from outside it (its width, its lean, and its height, which stands up the screen).
        let mut near = self.near.borrow_mut();
        near.clear();
        match self.grid.as_ref().filter(|g| g.count == self.objects.len()) {
            Some(grid) => {
                let reach = assets.defs.iter().map(|d| d.radius + 4.0 + 2.0 * d.top as f32 * opts.spacing.max(1.0)).fold(0.0, f32::max) * grid.scale + grid.alt;
                let (hw, hh) = (cam.view[0] * 0.5 + reach + 16.0, (cam.view[1] * 0.5 + reach + 16.0) / cam.squash.max(0.05));
                let (ex, ey) = (hw * cc.abs() + hh * cs.abs(), hw * cs.abs() + hh * cc.abs());
                let (c0, c1) = (grid.column(cam.center[0] - ex), grid.column(cam.center[0] + ex));
                let (r0, r1) = (grid.row(cam.center[1] - ey), grid.row(cam.center[1] + ey));
                for r in r0..=r1 {
                    let (a, b) = (grid.start[r * grid.cols + c0] as usize, grid.start[r * grid.cols + c1 + 1] as usize);
                    near.extend_from_slice(&grid.items[a..b]);
                }
                near.extend_from_slice(&grid.movers);
                // in the order the objects are stored, so the picture is the same with the grid as without
                near.sort_unstable();
            }
            None => near.extend(0..self.objects.len() as u32),
        }
        for o in near.iter().map(|&n| &self.objects[n as usize]) {
            let def = &assets.defs[o.def];
            let rel = [o.pos[0] - cam.center[0], o.pos[1] - cam.center[1]];
            let sx = rel[0] * cc - rel[1] * cs + cam.view[0] * 0.5 + cam.shake[0];
            let sy = (rel[0] * cs + rel[1] * cc) * cam.squash + cam.view[1] * 0.5 + cam.shake[1];
            // a swaying object can lean as far sideways as it is tall
            let sway = o.sway.unwrap_or(def.sway);
            let r = (def.radius + 4.0 + if sway > 0.0 { def.top as f32 * opts.spacing } else { 0.0 }) * o.scale.max(1.0);
            let tall = def.top as f32 * opts.spacing * o.scale.max(1.0) + o.alt + 8.0;
            let low = 3.0 + o.alt * SHADOW_SLOPE;
            if sx + r + low < 0.0 || sx - r > cam.view[0] || sy + r + low < 0.0 || sy - r - tall > cam.view[1] {
                continue;
            }
            seen += 1;
            emit_object(def, o, self.time + o.phase, cam.angle, opts, out);
        }
        seen
    }
}

/// A def's shadow slice that means it casts no ground shadow.
pub const NO_SHADOW: u32 = 1000;

/// How far a flying object's shadow slides away, in px per px of altitude.
const SHADOW_SLOPE: f32 = 0.3;
/// How much of the top's sideways bend the ground shadow follows.
const SHADOW_SWAY: f32 = 0.25;

fn frame(sheets: &[Sheet], t: f32, fps: f32) -> &Sheet {
    &sheets[(t * fps + 1e-4).floor().max(0.0) as usize % sheets.len()]
}

fn round(v: f32) -> f32 {
    (v + 0.5).floor()
}

struct Live<'a> {
    sheet: &'a Sheet,
    at: [f32; 2],
    rot: [f32; 2],
    z: i32,
    count: i32,
}

fn emit_object(def: &ObjectDef, o: &Object, t: f32, cam_angle: f32, opts: &Options, out: &mut Vec<Instance>) {
    let paint = &def.paints[o.paint];
    let body = frame(&paint.frames, t, def.fps);
    let turn = (o.turn + cam_angle) as f64;
    let (c, s) = (turn.cos() as f32, turn.sin() as f32);
    let (hw, hh) = ((def.w / 2) as f32, (def.h / 2) as f32);
    let alt = round(o.alt);
    let raise = alt + if def.bob.is_some() { round(def.curve(&def.bob, t)) } else { 0.0 };
    let alt_slices = round(alt / opts.spacing.max(0.25)) as i32;
    // A scaled object: its turn carries the scale (see FLAG_SCALED), its lighting looks that much further round each
    // pixel, and it is emitted one layer for every px of height, each showing the slice that is at that height.
    let scale = if o.scale > 0.0 { o.scale } else { 1.0 };
    let scaled = scale != 1.0;
    let light_scale = if scaled { ((def.light_scale as f32 * scale).round() as i16).clamp(1, 3) } else { def.light_scale as i16 };
    let flags = (paint.blink_base as i16 & 63) | (light_scale << 6) | (if def.veil { 63 << 9 } else { flash_flags(o.flash.min(0.98)) }) | if scaled { FLAG_SCALED } else { 0 };
    let (c, s) = (c * scale, s * scale);
    // Bend: the px a slice moves sideways at a full lean. It grows with the square of the slice's height, so the
    // base stays planted and the top reaches as far as the object is tall. Zero for objects that do not sway.
    let sway = o.sway.unwrap_or(def.sway).clamp(0.0, 1.0);
    let span = ((def.top as f32 - 1.0) * opts.spacing * scale).max(1.0);
    // `up` is how far above the ground the slice is drawn, in px
    // What is drawn to bend a lot and can be walked through (grass, pampas) is also trodden down by pushers. The
    // shader is told by a negative bend, which is why even the lowest slice gets a little: it is darkened in the
    // hollow too.
    let trodden = sway > 0.0 && def.sway > 0.5 && o.solid.is_none() && def.solid.is_none();
    let bend = |up: f32| if trodden { -(sway * up * up / span).max(1e-3) } else if sway > 0.0 { sway * up * up / span } else { 0.0 };

    let mut live: [Option<Live>; 8] = Default::default();
    let mut top = def.count as i32;
    for (n, p) in def.parts.iter().enumerate().take(8) {
        let pt = turn + def.curve(&p.turn, t) as f64;
        let z = p.z + round(def.step(&p.lift, t)) as i32;
        top = top.max(z + p.count as i32);
        live[n] = Some(Live {
            sheet: frame(&paint.parts[n], t, p.fps),
            at: [p.at[0] + def.curve(&p.move_x, t) + 0.5 - hw, p.at[1] + def.curve(&p.move_y, t) + 0.5 - hh],
            rot: [pt.cos() as f32 / scale, pt.sin() as f32 / scale],
            z,
            count: p.count as i32,
        });
    }

    let (bc, bs) = (c / (scale * scale), s / (scale * scale));
    // Slices drawn more than a px apart (a scaled object, or a camera tilted low) would show gaps between them:
    // then a layer is drawn for every px of height, each showing the slice at that height.
    let tall = if o.tall > 0.0 { o.tall } else { 1.0 };
    let stretched = scaled || opts.spacing * tall > 1.0;
    let mut slice = |layer: i32| {
        // as drawn, a layer is a slice; stretched, a layer is one px of height
        let (z, up) = if stretched { ((layer as f32 / (opts.spacing * scale * tall)) as i32, layer as f32) } else { (layer, layer as f32 * opts.spacing * tall) };
        let lift = round(up) + raise;
        let depth = (lift + 1.0 + z as f32 / 256.0) / DEPTH_RANGE;
        // the height the light pass, the sun's view and sight see is always in slices of the world (a layer of a
        // stretched stack is a px of lift, so it is turned back into slices), whatever the tilt
        let height = if stretched { (round(layer as f32 / opts.spacing.max(0.25)) as i32 + 1 + alt_slices) as i16 } else { (round(z as f32 * tall) as i32 + 1 + alt_slices) as i16 };
        if z < def.count as i32 {
            let sl = body.slices[z as usize];
            if sl.w > 0 {
                out.push(Instance {
                    anchor: o.pos,
                    part: [0.0, 0.0],
                    rot: [c, s, bc, bs],
                    ltd: [lift, t, depth, bend(up)],
                    rect: [sl.x, sl.y, sl.w, sl.h],
                    misc: [sl.ox, sl.oy, height, flags],
                });
            }
        }
        for (n, q) in live.iter().enumerate() {
            let Some(q) = q else { break };
            let zi = z - q.z;
            if zi < 0 || zi >= q.count {
                continue;
            }
            let sl = q.sheet.slices[zi as usize];
            if sl.w > 0 {
                out.push(Instance {
                    anchor: o.pos,
                    part: q.at,
                    rot: [c, s, q.rot[0], q.rot[1]],
                    ltd: [lift, t, depth + (n + 1) as f32 / (2048.0 * DEPTH_RANGE), bend(up)],
                    rect: [sl.x, sl.y, sl.w, sl.h],
                    misc: [sl.ox, sl.oy, height, flags],
                });
            }
        }
    };
    let layers = if stretched { (top as f32 * opts.spacing * scale * tall).ceil() as i32 } else { top };
    if opts.top_first {
        (0..layers).rev().for_each(&mut slice);
    } else {
        (0..layers).for_each(&mut slice);
    }

    // ground shadow: the footprint slice, drawn flat and below everything (none for a def whose shadow slice is
    // NO_SHADOW: a lock of hair or the like hung in the air, whose blob would lie loose on the ground)
    let sl = body.slices[(def.shadow_slice as usize).min(body.slices.len() - 1)];
    if sl.w > 0 && def.shadow_slice != NO_SHADOW {
        out.push(Instance {
            anchor: o.pos,
            part: [0.0, 0.0],
            rot: [c, s, bc, bs],
            ltd: [round(3.0 * scale) + round(o.alt * SHADOW_SLOPE), t, 0.5 / DEPTH_RANGE, if sway > 0.0 { sway * span * SHADOW_SWAY } else { 0.0 }],
            rect: [sl.x, sl.y, sl.w, sl.h],
            misc: [sl.ox, sl.oy, 0, flags | FLAG_SHADOW],
        });
    }
}

impl Motion {
    /// Moves a thing on by `dt`. `time` is the scene's clock, which the motions that follow a fixed path read.
    fn step(&self, pos: &mut [f32; 2], turn: &mut f32, world: [f32; 2], time: f32, dt: f32) {
        match *self {
            Motion::Still | Motion::Free => {}
            Motion::Travel { vel } => {
                pos[0] = (pos[0] + vel[0] * dt).rem_euclid(world[0]);
                pos[1] = (pos[1] + vel[1] * dt).rem_euclid(world[1]);
            }
            Motion::Patrol { x, y0, y1, speed, offset } => {
                // u runs 0..2: down the street for the first half, back up for the second, with a turn at each end
                const E: f32 = 0.06;
                let u = (time * speed / (y1 - y0) + offset).rem_euclid(2.0);
                let v = (u + E).rem_euclid(2.0);
                let along = if u < 1.0 { u } else { 2.0 - u };
                *pos = [x, y0 + (y1 - y0) * along];
                *turn = if v < 2.0 * E {
                    PI + PI * v / (2.0 * E)
                } else if v < 1.0 {
                    0.0
                } else if v < 1.0 + 2.0 * E {
                    PI * (v - 1.0) / (2.0 * E)
                } else {
                    PI
                };
            }
            Motion::Circle { centre, radius, speed } => {
                let a = time * speed * 2.0 * PI;
                *pos = [centre[0] + a.cos() * radius, centre[1] + a.sin() * radius];
                *turn = facing([-a.sin(), a.cos()]);
            }
            Motion::Pace { a, b, speed, offset } => {
                let d = [b[0] - a[0], b[1] - a[1]];
                let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-3);
                let u = (time * speed / len + offset).rem_euclid(2.0);
                let along = if u < 1.0 { u } else { 2.0 - u };
                *pos = [a[0] + d[0] * along, a[1] + d[1] * along];
                *turn = if u < 1.0 { facing(d) } else { facing([-d[0], -d[1]]) };
            }
        }
    }
}

/// Px added to an effect's depth, so a spark at a character's chest is not cut in half by that character.
const EFFECT_BIAS: f32 = 6.0;

impl Scene {
    /// The city with flat sprites in it, to prove them off-screen. Characters run through the gaps between the
    /// middle block's apartments and, both diagonals, across the block south of it, which is cleared of apartments
    /// to be a stage (a street is otherwise hidden behind the buildings south of it). On the stage: a row of eight
    /// standing still, one turned each way, a line of one burst of each effect every half second, falling petals,
    /// and two fighting; every second the fight lands a hit: flashes, sparks, blood and a shake. One more stands
    /// between two parked cars and one in front of an apartment.
    pub fn sprite_test(assets: &Assets, count: usize, seed: u64) -> Result<Scene, String> {
        let set = &assets.sprites;
        let sheet = |id: &str| set.sheet(id).ok_or_else(|| format!("the sprite test needs a sprite sheet called {id}"));
        let anim = |sheet: usize, name: &str| {
            set.sheets[sheet].anim(name).ok_or_else(|| format!("the sprite test needs sprite sheet {} to have an anim called {name}", set.sheets[sheet].id))
        };
        let people = [sheet("swordsman")?, sheet("bandit")?];
        let (mut idle, mut run) = ([0; 2], [0; 2]);
        for n in 0..2 {
            (idle[n], run[n]) = (anim(people[n], "idle")?, anim(people[n], "run")?);
        }
        let fight = [anim(people[0], "slash")?, anim(people[1], "hurt")?];
        let mut scene = Scene::city(assets, count, seed)?;
        let (pitch, block) = scene.streets.as_ref().map(|s| (s.pitch, s.block)).unwrap();
        let n = (scene.world[0] / pitch[0]).round() as usize;
        let o = [(n / 2) as f32 * pitch[0], (n / 2) as f32 * pitch[1]];
        let at = |x: f32, y: f32| [o[0] + x, o[1] + y];

        // clear the stage: no traffic on the street below the block, nobody walking the street beside it, and no
        // apartments on the block south of it
        let (car, walker, apartment) = (assets.def("car"), assets.def("walker"), assets.def("apartment"));
        scene.objects.retain(|ob| {
            let south = ob.pos[1] > o[1] + block[1] && ob.pos[1] < o[1] + pitch[1];
            let traffic = Some(ob.def) == car && matches!(ob.motion, Motion::Travel { .. }) && south;
            let beside = Some(ob.def) == walker && matches!(ob.motion, Motion::Patrol { x, y0, .. } if x > o[0] && x < o[0] + pitch[0] && y0 > o[1] && y0 < o[1] + pitch[1]);
            let stage = Some(ob.def) == apartment && ob.pos[0] > o[0] && ob.pos[0] < o[0] + block[0] && ob.pos[1] > o[1] + pitch[1] && ob.pos[1] < o[1] + pitch[1] + block[1];
            !(traffic || beside || stage)
        });
        let nearest = |objects: &[Object], def: Option<usize>, p: [f32; 2]| {
            let far = |ob: &Object| (ob.pos[0] - p[0]).powi(2) + (ob.pos[1] - p[1]).powi(2);
            (0..objects.len()).filter(|&i| Some(objects[i].def) == def && matches!(objects[i].motion, Motion::Still)).min_by(|&a, &b| far(&objects[a]).total_cmp(&far(&objects[b])))
        };
        let flashing = [nearest(&scene.objects, car, at(block[0] + 16.0, 126.0)), nearest(&scene.objects, apartment, at(162.0, 118.0))].into_iter().flatten().collect();

        let mut sprites = Vec::new();
        // runners: two on every path, half a round trip apart, so both ways along it are always on show
        let paths = [
            (at(52.0, -20.0), at(52.0, block[1] + 20.0)),      // through a gap between the apartments: down and up
            (at(140.0, -20.0), at(140.0, block[1] + 20.0)),
            (at(-20.0, 52.0), at(block[0] + 20.0, 52.0)),      // through a gap across the block: right and left
            (at(10.0, 236.0), at(140.0, 366.0)),               // across the stage: both diagonals
            (at(180.0, 236.0), at(50.0, 366.0)),
        ];
        for (n, &(a, b)) in paths.iter().enumerate() {
            for half in 0..2 {
                let who = (n + half) % 2;
                sprites.push(Sprite { motion: Motion::Pace { a, b, speed: 30.0, offset: half as f32 + n as f32 * 0.13 }, ..Sprite::new(people[who], run[who], a, 0.0) });
            }
        }
        // eight standing in a row, turned 0, 45, 90 ... degrees: the row shows every direction of the sheet
        for k in 0..8 {
            let who = k % 2;
            sprites.push(Sprite { time: k as f32 * 0.1, ..Sprite::new(people[who], idle[who], at(18.0 + k as f32 * 22.0, 252.0), k as f32 * PI / 4.0) });
        }
        // one between two parked cars (behind the near one), one in front of an apartment
        sprites.push(Sprite::new(people[0], idle[0], at(block[0] + 16.0, 54.0), 0.0));
        sprites.push(Sprite::new(people[1], idle[1], at(30.0, 142.0), 0.0));
        let attacker = sprites.len();
        sprites.push(Sprite::new(people[0], idle[0], at(120.0, 340.0), facing([1.0, 0.0])));
        sprites.push(Sprite::new(people[1], idle[1], at(140.0, 340.0), facing([-1.0, 0.0])));
        scene.sprites = sprites;

        let kinds = ["slash", "spark", "dust", "petal", "blood", "hit"].map(|id| set.sheet(id));
        if let Some(petal) = kinds[3] {
            let shape = Burst { up: [0.0, 6.0], scatter: 14.0, ..scene.effects.preset(petal) };
            scene.effects.emitters.push(Emitter { kind: petal, pos: at(40.0, 330.0), height: 46.0, rate: 10.0, left: f32::INFINITY, shape, owed: 0.0 });
        }
        scene.focus = at(120.0, 200.0);
        scene.show = Some(Show { origin: o, rounds: 0, attacker, victim: attacker + 1, kinds, flashing, fight, idle });
        Ok(scene)
    }

    /// Runs the sprite test's script; does nothing in any other scene.
    fn play_show(&mut self, dt: f32) {
        let Some(mut show) = self.show.take() else { return };
        let fade = |flash: &mut f32| *flash = (*flash - dt * 4.0).max(0.0);
        show.flashing.iter().for_each(|&i| fade(&mut self.objects[i].flash));
        fade(&mut self.sprites[show.victim].flash);
        let origin = show.origin;
        let at = |x: f32, y: f32| [origin[0] + x, origin[1] + y];
        while self.time >= (show.rounds + 1) as f32 * ROUND {
            show.rounds += 1;
            let fx = &mut self.effects;
            // one of each along the street, then sparks against a wall and sparks behind a parked car
            let lined_up = [(14.0, 1), (10.0, 14), (0.0, 8), (18.0, 8), (14.0, 10), (14.0, 1)];
            for (k, (height, count)) in lined_up.into_iter().enumerate() {
                let Some(kind) = show.kinds[k] else { continue };
                let shape = Burst { angle: if k == 0 { show.rounds as f32 * 0.8 } else { 0.0 }, ..fx.preset(kind) };
                fx.burst_with(kind, at(24.0 + k as f32 * 28.0, 296.0), height, count, &shape);
            }
            if let Some(spark) = show.kinds[1] {
                fx.burst(spark, at(118.0, 139.0), 12.0, 10);
                fx.burst(spark, at(208.0, 54.0), 6.0, 8);
            }
            let people = &mut self.sprites;
            if show.rounds % 2 == 0 {
                // the hit: the attacker swings, the victim flashes white and bleeds, the picture shakes
                let hit_at = people[show.victim].pos;
                for (who, name) in [(show.attacker, 0usize), (show.victim, 1)] {
                    people[who].anim = show.fight[name];
                    people[who].time = 0.0;
                }
                people[show.victim].flash = 1.0;
                for &i in &show.flashing {
                    self.objects[i].flash = 1.0;
                }
                if let Some(slash) = show.kinds[0] {
                    fx.burst(slash, [hit_at[0] - 8.0, hit_at[1]], 16.0, 1);
                }
                if let Some(spark) = show.kinds[1] {
                    let shape = Burst { dir: [1.0, 0.0], cone: 0.7, ..fx.preset(spark) };
                    fx.burst_with(spark, hit_at, 16.0, 12, &shape);
                }
                if let Some(blood) = show.kinds[4] {
                    fx.burst(blood, hit_at, 16.0, 8);
                }
                if let Some(hit) = show.kinds[5] {
                    fx.burst(hit, hit_at, 16.0, 1);
                }
                self.shake.kick(4.0);
            } else {
                for who in [show.attacker, show.victim] {
                    people[who].anim = show.idle[who - show.attacker];
                    people[who].time = 0.0;
                }
            }
        }
        self.show = Some(show);
    }

    /// Writes every flat sprite and particle in view: solid sprites and their blob shadows into `solid`, blended
    /// ones into `effects`. Returns how many sprites and how many particles were in view.
    pub fn emit_sprites(&self, assets: &Assets, cam: &Camera, solid: &mut Vec<SpriteInstance>, effects: &mut Vec<SpriteInstance>) -> (usize, usize) {
        solid.clear();
        effects.clear();
        let sheets = &assets.sprites.sheets;
        let (cc, cs) = (cam.angle.cos(), cam.angle.sin());
        // is a picture reaching `reach` px from a point `height` px over `pos` in the picture at all?
        let in_view = |pos: [f32; 2], height: f32, reach: f32| {
            let rel = [pos[0] - cam.center[0], pos[1] - cam.center[1]];
            let sx = rel[0] * cc - rel[1] * cs + cam.view[0] * 0.5 + cam.shake[0];
            let sy = (rel[0] * cs + rel[1] * cc) * cam.squash + cam.view[1] * 0.5 + cam.shake[1] - height;
            sx + reach >= 0.0 && sx - reach <= cam.view[0] && sy + reach + height >= 0.0 && sy - reach <= cam.view[1]
        };
        let mut seen = (0, 0);
        for s in &self.sprites {
            let Some(sheet) = sheets.get(s.sheet) else { continue };
            let reach = (sheet.frame[0] + sheet.frame[1]) as f32 * s.scale.abs() + 4.0;
            if s.anim >= sheet.anims.len() || !in_view(s.pos, s.alt, reach) {
                continue;
            }
            seen.0 += 1;
            let effect = sheet.is_effect();
            let alt = round(s.alt.max(0.0));
            let cell = SpriteInstance {
                anchor: s.pos,
                lss: [alt, s.scale, s.spin, if effect { EFFECT_BIAS } else { 0.0 }],
                rect: sheet.cell(s.anim, sheet.dir(s.anim, s.turn + cam.angle), sheet.frame_at(s.anim, s.time)),
                misc: [sheet.pivot[0] as i16, sheet.pivot[1] as i16, (sheet.height + alt + 1.0) as i16, sheet.additive as i16 * SPRITE_ADDITIVE | sheet.glow as i16 * SPRITE_GLOW],
                tint: s.tint,
                extra: [(s.flash.clamp(0.0, 1.0) * 255.0 + 0.5) as u8, 0, 0, 0],
            };
            if effect {
                effects.push(cell);
                continue;
            }
            solid.push(SpriteInstance { tint: [s.tint[0], s.tint[1], s.tint[2], 255], ..cell });
            if sheet.shadow > 0.0 {
                // the blob shrinks a little and slides away as the sprite leaves the ground, like an object's shadow
                let rx = (sheet.shadow * s.scale * (1.0 - alt / 200.0).max(0.5)).max(1.0);
                solid.push(SpriteInstance {
                    anchor: s.pos,
                    // slid toward the lower right as far as the shadows of the things about it, so it shows beside the feet
                    lss: [4.0 + round(alt * SHADOW_SLOPE), 1.0, 0.0, 0.0],
                    rect: [0; 4],
                    misc: [round(rx) as i16, round(rx * cam.squash * 0.8).max(1.0) as i16, 0, SPRITE_BLOB],
                    tint: [0, 0, 0, 255],
                    extra: [0; 4],
                });
            }
        }
        for p in &self.effects.particles {
            let Some(sheet) = sheets.get(p.kind) else { continue };
            let scale = p.scale();
            if !in_view(p.pos, p.height, (sheet.frame[0] + sheet.frame[1]) as f32 * scale + 4.0) {
                continue;
            }
            seen.1 += 1;
            // the sheet's first animation: round and round if it loops, otherwise once over the particle's life
            let a = &sheet.anims[0];
            let frame = if a.looped { sheet.frame_at(0, p.age) } else { ((p.age / p.life * a.frames as f32) as u32).min(a.frames - 1) };
            effects.push(SpriteInstance {
                anchor: p.pos,
                lss: [round(p.height), scale, p.angle, EFFECT_BIAS],
                rect: sheet.cell(0, 0, frame),
                misc: [sheet.pivot[0] as i16, sheet.pivot[1] as i16, 0, sheet.additive as i16 * SPRITE_ADDITIVE | sheet.glow as i16 * SPRITE_GLOW],
                tint: [p.tint[0], p.tint[1], p.tint[2], (p.tint[3] as f32 * p.alpha() + 0.5) as u8],
                extra: [(p.flash.clamp(0.0, 1.0) * 255.0 + 0.5) as u8, 0, 0, 0],
            });
        }
        seen
    }
}
