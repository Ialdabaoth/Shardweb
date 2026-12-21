//! People, drawn in code as sprite stacks the engine lights by their normals (Heph 2026-12-17: SoM / CT / DQ
//! warmth, but sleeker, as there are no black outlines). The figure is a list of solid shapes (ellipsoids, tapered
//! tubes, rounded boxes, and one shape cut by another), each of one material; a voxel takes the material of the
//! first shape that holds it, and its normal from the gradient of all of them blended, so the body reads as one form.
//!
//! What stands in for the outline: a few strong masses (hair, head, hands, boots, the tool), cloth in muted
//! hue-shifted ramps against saturated metal, and TRIM, a band of bronze round the edges of the trimmed cloth, as the
//! gold edging in the references draws their shapes. A glowing gem is an emissive colour (a lamp pixel).
//!
//! Proportions: about three heads tall (32 slices, the head 10), front toward +y.

use crate::grow::{add, len, lit_std, mul, sub, unit, Sheet, V3, LIGHT};

pub type Ramp = [[u8; 3]; 4];

pub const SKIN: Ramp = [[150, 92, 96], [202, 134, 116], [236, 180, 148], [252, 222, 192]];
pub const AUBURN: Ramp = [[92, 36, 52], [150, 62, 58], [204, 104, 70], [240, 156, 96]];
pub const CREAM: Ramp = [[120, 112, 140], [176, 170, 176], [220, 214, 200], [246, 242, 226]];
pub const LEATHER: Ramp = [[66, 46, 56], [104, 74, 70], [146, 108, 88], [186, 148, 116]];
pub const SLATE: Ramp = [[52, 58, 90], [82, 96, 128], [118, 138, 164], [160, 182, 198]];
pub const DARK_LEATHER: Ramp = [[40, 30, 40], [70, 50, 54], [104, 76, 68], [140, 108, 88]];
pub const BRONZE: Ramp = [[96, 52, 36], [168, 104, 44], [222, 162, 64], [255, 226, 140]];
pub const IRON: Ramp = [[40, 44, 60], [74, 82, 100], [118, 128, 142], [176, 186, 196]];
pub const WOOD: Ramp = [[70, 40, 40], [118, 72, 52], [160, 108, 70], [200, 150, 100]];
pub const GLASS: Ramp = [[30, 70, 80], [50, 120, 120], [90, 180, 170], [180, 240, 220]];
/// A gem that glows: drawn in this one colour, which the object lists as emissive.
pub const GEM: [u8; 3] = [120, 255, 214];
/// Slices above the head's middle where the face's top row (the lashes) is drawn.
const FACE_UP: i32 = 1;
const LASH: [u8; 3] = [46, 26, 40];
/// A closed or half-closed lid: a soft warm line, not a black one (Heph: no black eyeliner).
const LID: [u8; 3] = [132, 80, 86];
pub const SHINE: [u8; 3] = [255, 252, 244];
const BLUSH: [u8; 3] = [244, 150, 146];
const MOUTH: [u8; 3] = [178, 92, 96];

/// An anime face at sprite size: big eyes set low (a lash over three px of iris, darkest at the top, the light
/// catching the outer top), blush under them, a mouth of one px. `iris`: dark, middle, light.
/// The face at twice the detail: eyes five px wide and five tall with a two-px catchlight and a darker pupil,
/// a lower lash, blush three px wide, a mouth of two, and brows in a deep tone of the hair (`brow`).
pub fn anime_face2(iris: [[u8; 3]; 3], brow: [u8; 3]) -> Vec<(i32, i32, [u8; 3])> {
    let brow = [brow[0] / 2, brow[1] / 2, brow[2] / 2];
    let mut left: Vec<(i32, i32, [u8; 3])> = Vec::new();
    for x in -8..=-5 {
        left.push((x, 2, brow));
    }
    // no dark lash line over the eye: the top row is the iris's own dark tone
    for x in -8..=-4 {
        left.push((x, 0, iris[0]));
    }
    for (x, z, c) in [
        (-8, -1, SHINE), (-7, -1, SHINE), (-6, -1, iris[0]), (-5, -1, iris[0]), (-4, -1, iris[0]),
        (-8, -2, SHINE), (-7, -2, iris[0]), (-6, -2, iris[0]), (-5, -2, iris[0]), (-4, -2, iris[1]),
        (-8, -3, iris[1]), (-7, -3, iris[0]), (-6, -3, LASH), (-5, -3, iris[0]), (-4, -3, iris[1]),
        (-8, -4, iris[1]), (-7, -4, iris[1]), (-6, -4, iris[0]), (-5, -4, iris[1]), (-4, -4, iris[1]),
        (-8, -5, iris[2]), (-7, -5, iris[2]), (-6, -5, iris[2]), (-5, -5, SHINE), (-4, -5, iris[2]),
        (-7, -6, iris[0]), (-6, -6, iris[0]), (-5, -6, iris[0]),
        (-10, -7, BLUSH), (-9, -7, BLUSH), (-8, -7, BLUSH),
    ] {
        left.push((x, z, c));
    }
    for e in left.iter_mut() {
        e.0 += 1;
    }
    let mut f = left.clone();
    f.extend(left.iter().map(|&(x, z, c)| (-1 - x, z, c)));
    f.push((-1, -9, MOUTH));
    f.push((0, -9, MOUTH));
    f
}

pub fn anime_face(iris: [[u8; 3]; 3]) -> Vec<(i32, i32, [u8; 3])> {
    // the left eye (x from the middle line, which runs between px -1 and 0); the right is its mirror
    let left = [
        (-4, 0, iris[0]), (-3, 0, iris[0]),
        (-4, -1, SHINE), (-3, -1, iris[0]),
        (-4, -2, iris[2]), (-3, -2, iris[1]),
        (-5, -3, BLUSH), (-4, -3, BLUSH),
    ];
    let mut f: Vec<(i32, i32, [u8; 3])> = left.to_vec();
    f.extend(left.iter().map(|&(x, z, c)| (-1 - x, z, c)));
    f.push((0, -4, MOUTH));
    f
}

/// Faces: eyes open; shut tight (timid, running blind); a smirk (lids half down, one corner of the mouth up).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Open,
    Shut,
    Smirk,
}

pub fn mood_face(iris: [[u8; 3]; 3], mood: Mood) -> Vec<(i32, i32, [u8; 3])> {
    let left: Vec<(i32, i32, [u8; 3])> = match mood {
        Mood::Open => return anime_face(iris),
        // a squeezed lid: a line bowed down at the outer end, blush right under it
        Mood::Shut => vec![(-5, -2, LID), (-4, -1, LID), (-3, -1, LID), (-5, -3, BLUSH), (-4, -3, BLUSH), (-3, -3, BLUSH)],
        // the lid drawn half over the iris: lash on the shine's row, the iris below
        Mood::Smirk => vec![(-5, -1, LID), (-4, -1, LID), (-3, -1, LID), (-4, -2, iris[1]), (-3, -2, iris[2]), (-5, -3, BLUSH)],
    };
    let mut f = left.clone();
    f.extend(left.iter().map(|&(x, z, c)| (-1 - x, z, c)));
    match mood {
        Mood::Smirk => f.extend([(0, -4, MOUTH), (1, -4, MOUTH), (2, -3, MOUTH)]),
        _ => f.push((0, -4, MOUTH)),
    }
    f
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mat {
    Skin,
    /// The front of the face: skin lit flat, so nothing shaded runs into the eyes (Heph 2026-12-19: "the shading
    /// confusing what does and doesnt count as eye").
    Face,
    Hair,
    Shirt,
    Apron,
    Trousers,
    Boots,
    Gloves,
    Bronze,
    Iron,
    Wood,
    Glass,
    Gem,
}

impl Mat {
    /// Cloth edged in bronze where it meets something else.
    fn trimmed(self) -> bool {
        matches!(self, Mat::Apron)
    }
}

pub enum Shape {
    /// Centre, radii.
    Ell(V3, V3),
    /// A tube from a (radius ra) to b (radius rb).
    Tube(V3, V3, f32, f32),
    /// Rounded box: centre, half sizes, rounding.
    Boxy(V3, V3, f32),
    /// The first shape with the second taken out of it.
    Cut(Box<Shape>, Box<Shape>),
    /// The first shape only where the second also is.
    And(Box<Shape>, Box<Shape>),
    /// A shape carried by a rigid move (given here as its inverse: world to the shape's own place).
    Moved(Box<Shape>, Rigid),
    /// A loft through sections (z, cx, cy, rx, ry), each a superellipse of power n, smoothly interpolated.
    Loft(Vec<[f32; 5]>, f32),
    /// Any of these.
    Or(Vec<Shape>),
    /// One piece of a smooth body: the whole set blended (smooth union, width k), claimed only where piece i is
    /// the nearest and (if given) inside the region, measured in piece i's rest place.
    Group(std::sync::Arc<Vec<Shape>>, f32, usize, Option<Box<Shape>>),
}

impl Shape {
    /// The shape with every point moved by `f` and every size scaled by `k` (x, y, z).
    fn map(&self, f: &dyn Fn(V3) -> V3, k: V3) -> Shape {
        let sc = |r: V3| [r[0] * k[0], r[1] * k[1], r[2] * k[2]];
        let rk = (k[0] + k[1] + k[2]) / 3.0;
        match self {
            Shape::Ell(c, r) => Shape::Ell(f(*c), sc(*r)),
            Shape::Tube(a, b, ra, rb) => Shape::Tube(f(*a), f(*b), ra * rk, rb * rk),
            Shape::Boxy(c, h, r) => Shape::Boxy(f(*c), sc(*h), r * rk),
            Shape::Cut(a, b) => Shape::Cut(Box::new(a.map(f, k)), Box::new(b.map(f, k))),
            Shape::And(a, b) => Shape::And(Box::new(a.map(f, k)), Box::new(b.map(f, k))),
            Shape::Moved(..) | Shape::Group(..) => unreachable!("map before moving"),
            Shape::Loft(secs, n) => Shape::Loft(secs.iter().map(|q| { let c = f([q[1], q[2], q[0]]); [c[2], c[0], c[1], q[3] * k[0], q[4] * k[1]] }).collect(), *n),
            Shape::Or(v) => Shape::Or(v.iter().map(|a| a.map(f, k)).collect()),
        }
    }

    /// About where the shape is.
    fn middle(&self) -> V3 {
        match self {
            Shape::Ell(c, _) | Shape::Boxy(c, _, _) => *c,
            Shape::Tube(a, b, _, _) => mul(add(*a, *b), 0.5),
            Shape::Cut(a, _) | Shape::And(a, _) | Shape::Moved(a, _) => a.middle(),
            Shape::Loft(secs, _) => { let q = secs[secs.len() / 2]; [q[1], q[2], q[0]] }
            Shape::Or(v) => v[0].middle(),
            Shape::Group(all, _, i, _) => all[*i].middle(),
        }
    }

    fn d(&self, p: V3) -> f32 {
        match self {
            Shape::Ell(c, r) => {
                let q = sub(p, *c);
                let k = len([q[0] / r[0], q[1] / r[1], q[2] / r[2]]);
                (k - 1.0) * r[0].min(r[1]).min(r[2])
            }
            Shape::Tube(a, b, ra, rb) => {
                let ab = sub(*b, *a);
                let t = (crate::grow::dot(sub(p, *a), ab) / crate::grow::dot(ab, ab).max(1e-6)).clamp(0.0, 1.0);
                len(sub(p, add(*a, mul(ab, t)))) - (ra + (rb - ra) * t)
            }
            Shape::Boxy(c, h, r) => {
                let q = [(p[0] - c[0]).abs() - h[0] + r, (p[1] - c[1]).abs() - h[1] + r, (p[2] - c[2]).abs() - h[2] + r];
                len([q[0].max(0.0), q[1].max(0.0), q[2].max(0.0)]) + q[0].max(q[1]).max(q[2]).min(0.0) - r
            }
            Shape::Cut(a, b) => a.d(p).max(-b.d(p)),
            Shape::And(a, b) => a.d(p).max(b.d(p)),
            Shape::Moved(a, back) => a.d(back.apply(p)),
            Shape::Loft(secs, n) => folk::loft_d(secs, *n, p),
            Shape::Or(v) => v.iter().fold(f32::MAX, |m, a| m.min(a.d(p))),
            Shape::Group(all, k, i, region) => {
                // every piece of a body asks the same point in turn: remember the last answer
                thread_local!(static LAST: std::cell::Cell<(usize, V3, f32, usize)> = const { std::cell::Cell::new((0, [f32::NAN; 3], 0.0, 0)) });
                let key = std::sync::Arc::as_ptr(all) as usize;
                let (lk, lp, lu, la) = LAST.with(|c| c.get());
                let (u, arg) = if lk == key && lp == p {
                    (lu, la)
                } else {
                    let (mut u, mut best, mut arg) = (f32::MAX, f32::MAX, 0);
                    for (j, a) in all.iter().enumerate() {
                        let d = a.d(p);
                        u = if j == 0 { d } else { smin(u, d, *k) };
                        if d < best {
                            best = d;
                            arg = j;
                        }
                    }
                    LAST.with(|c| c.set((key, p, u, arg)));
                    (u, arg)
                };
                let mine = arg == *i && region.as_ref().map_or(true, |r| r.d(match &all[*i] { Shape::Moved(_, b) => b.apply(p), _ => p }) <= 0.0);
                if mine { u } else { u.max(0.05) }
            }
        }
    }

    /// The distance to shade by: a smooth body's piece is shaded as the whole body.
    fn shade_d(&self, p: V3) -> f32 {
        match self {
            Shape::Group(all, k, _, _) => all.iter().enumerate().fold(f32::MAX, |u, (j, a)| if j == 0 { a.d(p) } else { smin(u, a.d(p), *k) }),
            _ => self.d(p),
        }
    }
    /// Parts of one smooth body count as one holder (for shade from what hangs over).
    fn owner(&self, i: usize) -> usize {
        match self {
            Shape::Group(all, ..) => std::sync::Arc::as_ptr(all) as usize,
            _ => i,
        }
    }
}

#[path = "folk.rs"]
pub mod folk;

pub struct Part {
    pub shape: Shape,
    pub mat: Mat,
}

// ---------------------------------------------------------------- the rig

/// The bones, each turning about its pivot and carrying its children.
pub const PELVIS: usize = 0;
pub const TORSO: usize = 1;
pub const HEAD: usize = 2;
pub const UPPER_R: usize = 3;
pub const LOWER_R: usize = 4;
pub const UPPER_L: usize = 5;
pub const LOWER_L: usize = 6;
pub const THIGH_R: usize = 7;
pub const SHIN_R: usize = 8;
pub const FOOT_R: usize = 9;
pub const THIGH_L: usize = 10;
pub const SHIN_L: usize = 11;
pub const FOOT_L: usize = 12;
pub const TOOL: usize = 13;
/// The upper spine: the ribs, shoulders and neck turn on it above the waist (`TORSO` is the waist), so a body
/// can arch or curl and not only tip like a plank.
pub const CHEST: usize = 14;
pub const BONES: usize = 15;
/// Each bone's parent (the pelvis has none), in an order where a parent comes before its children.
const PARENT: [usize; BONES] = [usize::MAX, PELVIS, CHEST, CHEST, UPPER_R, CHEST, UPPER_L, PELVIS, THIGH_R, SHIN_R, PELVIS, THIGH_L, SHIN_L, LOWER_R, TORSO];
/// The bones with every parent before its children.
const ORDER: [usize; BONES] = [PELVIS, TORSO, CHEST, HEAD, UPPER_R, LOWER_R, UPPER_L, LOWER_L, THIGH_R, SHIN_R, FOOT_R, THIGH_L, SHIN_L, FOOT_L, TOOL];

/// A pose: each bone's turn about its pivot, as (pitch: about x, + swings a hanging limb forward; roll: about y,
/// + tips toward +x; for an arm or a leg it is the spread instead: + carries the limb out toward +x, the right
/// side, - toward the left, whichever way it is pitched; yaw: about z, + turns toward the right hand), and the whole body's shift. `tool_on`: the
/// tool rides this bone (the right hand by default; the torso for slung on the back).
#[derive(Clone, Copy)]
pub struct Pose {
    pub turn: [[f32; 3]; BONES],
    pub shift: V3,
    pub tool_on: usize,
    /// Draw the tail past its root (false: the game hangs it as a spring chain of `lock` objects).
    pub tail: bool,
    /// The face painted on.
    pub mood: Mood,
    /// A robe's hem blown back (1: hard, by a blast leaving the hands) and lifted and flared (1: by gathered power).
    pub blow: f32,
    pub lift: f32,
    /// Taken as given (motion capture): the rebuilt folk do not re-solve the legs to plant the feet.
    pub exact: bool,
}

impl Default for Pose {
    fn default() -> Pose {
        Pose { turn: [[0.0; 3]; BONES], shift: [0.0; 3], tool_on: LOWER_R, tail: true, mood: Mood::Open, blow: 0.0, lift: 0.0, exact: false }
    }
}

type M3 = [[f32; 3]; 3];

fn mmul(a: &M3, b: &M3) -> M3 {
    let mut m = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}
fn mv(a: &M3, v: V3) -> V3 {
    [a[0][0] * v[0] + a[0][1] * v[1] + a[0][2] * v[2], a[1][0] * v[0] + a[1][1] * v[1] + a[1][2] * v[2], a[2][0] * v[0] + a[2][1] * v[1] + a[2][2] * v[2]]
}
fn rot(t: [f32; 3]) -> M3 {
    let (sp, cp) = t[0].sin_cos();
    let (sr, cr) = t[1].sin_cos();
    let (sy, cy) = t[2].sin_cos();
    let rx = [[1.0, 0.0, 0.0], [0.0, cp, -sp], [0.0, sp, cp]];
    let ry = [[cr, 0.0, sr], [0.0, 1.0, 0.0], [-sr, 0.0, cr]];
    let rz = [[cy, -sy, 0.0], [sy, cy, 0.0], [0.0, 0.0, 1.0]];
    mmul(&rz, &mmul(&ry, &rx))
}

/// A rigid move: p -> m p + t.
#[derive(Clone, Copy)]
pub struct Rigid {
    m: M3,
    t: V3,
}

impl Rigid {
    const ID: Rigid = Rigid { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };
    pub fn apply(&self, p: V3) -> V3 {
        add(mv(&self.m, p), self.t)
    }
    fn then(&self, inner: &Rigid) -> Rigid {
        Rigid { m: mmul(&self.m, &inner.m), t: add(mv(&self.m, inner.t), self.t) }
    }
    pub fn inverse(&self) -> Rigid {
        let m = [[self.m[0][0], self.m[1][0], self.m[2][0]], [self.m[0][1], self.m[1][1], self.m[2][1]], [self.m[0][2], self.m[1][2], self.m[2][2]]];
        let t = mv(&m, self.t);
        Rigid { m, t: [-t[0], -t[1], -t[2]] }
    }
    /// Turning by `r` about `pivot`.
    fn about(pivot: V3, r: [f32; 3]) -> Rigid {
        let m = rot(r);
        Rigid { m, t: sub(pivot, mv(&m, pivot)) }
    }
}

/// Where every bone is carried to in `pose`, given the bones' pivots at rest.
fn bone_moves(pose: &Pose, pivots: &[V3; BONES]) -> [Rigid; BONES] {
    let mut out = [Rigid::ID; BONES];
    for b in ORDER {
        // A limb is spread sideways first and then swung forward or back, so a spread arm or leg stays out to
        // its own side however high it is lifted. (Before 2026-12-18 it was pitched first and then rolled the
        // other way: a hanging limb "spread" inward, and every wide stance stood with its thighs crossed. The
        // skeleton pictures Heph asked for showed it.)
        let limb = matches!(b, UPPER_R | LOWER_R | UPPER_L | LOWER_L | THIGH_R | SHIN_R | FOOT_R | THIGH_L | SHIN_L | FOOT_L);
        let local = if limb {
            let t = pose.turn[b];
            let m = mmul(&rot([0.0, 0.0, t[2]]), &mmul(&rot([t[0], 0.0, 0.0]), &rot([0.0, -t[1], 0.0])));
            Rigid { m, t: sub(pivots[b], mv(&m, pivots[b])) }
        } else {
            Rigid::about(pivots[b], pose.turn[b])
        };
        let parent = if b == TOOL { if pose.tool_on == TORSO { CHEST } else { pose.tool_on } } else { PARENT[b] };
        out[b] = if parent == usize::MAX { Rigid { m: Rigid::ID.m, t: pose.shift }.then(&local) } else { out[parent].then(&local) };
    }
    out
}

/// A figure: its parts (the first that holds a voxel colours it) and its face.
pub struct Figure {
    pub parts: Vec<Part>,
    /// The face, painted on the front of the head: (x, z) from the head's middle, colour.
    pub face: Vec<(i32, i32, [u8; 3])>,
    /// The face for twice as fine a sheet.
    pub face2: Vec<(i32, i32, [u8; 3])>,
    pub head: V3,
    /// How the head has moved from rest (carries the tail's root).
    pub carry: Rigid,
    /// How the hips have moved from rest (carries a sash's root).
    pub hips: Rigid,
    /// Where the right and left hands are.
    pub hands: [V3; 2],
    /// The tip of a blade held in the right hand and the middle of a board on the left arm (the Red Mage's).
    pub marks: [V3; 2],
    /// Where the right and left feet are.
    pub feet: [V3; 2],
    /// The skeleton as posed, bone by bone (from, to), for looking at a pose without its flesh.
    pub bones: Vec<(V3, V3)>,
    pub pal: Pal,
    /// Face marks painted in screen px about points on the head (the rebuilt folk): see folk::paint.
    pub feats: Vec<folk::Feat>,
    /// Where the game hangs its spring chains from (the rebuilt folk only; see monk_roots and the like).
    pub roots: Vec<V3>,
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

impl Figure {
    fn ramp(&self, m: Mat) -> &Ramp {
        match m {
            Mat::Skin | Mat::Face => &self.pal.skin,
            Mat::Hair => &self.pal.hair,
            Mat::Shirt => &self.pal.top,
            Mat::Apron => &self.pal.over,
            Mat::Trousers => &self.pal.legs,
            Mat::Boots | Mat::Gloves => &self.pal.boots,
            Mat::Bronze => &self.pal.trim,
            Mat::Iron => &self.pal.metal,
            Mat::Wood => &self.pal.wood,
            Mat::Glass | Mat::Gem => &GLASS,
        }
    }
    fn field(&self, p: V3) -> f32 {
        self.parts.iter().fold(f32::MAX, |acc, q| if acc == f32::MAX { q.shape.d(p) } else { smin(acc, q.shape.d(p), 0.6) })
    }

    /// Into slices, w x h px and `count` slices, the figure's (0, 0) at the sheet's middle.
    pub fn sheet(&self, w: usize, h: usize, count: usize) -> Sheet {
        self.sheet_at(w, h, count, 1)
    }

    /// The same at `res` voxels a unit (2: twice as fine, so the sheet sizes are in fine voxels).
    pub fn sheet_at(&self, w: usize, h: usize, count: usize, res: usize) -> Sheet {
        let r = res as f32;
        let mut s = Sheet::new(w, h, count);
        let centre = |x: usize, y: usize, z: usize| [(x as f32 + 0.5 - w as f32 * 0.5) / r, (y as f32 + 0.5 - h as f32 * 0.5) / r, (z as f32 + 0.5) / r];
        // who holds each voxel
        let mut mat: Vec<Option<Mat>> = vec![None; w * h * count];
        let mut holder: Vec<usize> = vec![0; w * h * count];
        let at = |x: usize, y: usize, z: usize| (z * h + y) * w + x;
        for z in 0..count {
            for y in 0..h {
                for x in 0..w {
                    let p = centre(x, y, z);
                    if let Some(i) = self.parts.iter().position(|q| q.shape.d(p) <= 0.0) {
                        mat[at(x, y, z)] = Some(self.parts[i].mat);
                        holder[at(x, y, z)] = i;
                    }
                }
            }
        }
        let get = |x: i32, y: i32, z: i32| -> Option<Mat> {
            if x < 0 || y < 0 || z < 0 || x as usize >= w || y as usize >= h || z as usize >= count {
                None
            } else {
                mat[at(x as usize, y as usize, z as usize)]
            }
        };
        for z in 0..count as i32 {
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    let Some(m) = get(x, y, z) else { continue };
                    // every voxel is painted as surface: the tilted camera sees past a slice's front row into the
                    // ones behind it wherever the form slopes back (a chin, a cheek), so there is no dark core
                    if m == Mat::Gem {
                        s.set(z, x, y, GEM);
                        continue;
                    }
                    if m == Mat::Face {
                        // one flat tone facing the camera; the game's light still tints it, but never shades it
                        s.set_lit(z, x, y, &self.pal.skin, unit([0.0, 0.8, 0.6]), 0.62);
                        continue;
                    }
                    let p = centre(x as usize, y as usize, z as usize);
                    // the normal of the part that holds the voxel, alone: each part is shaded as one simple form
                    // (one lit side, one shaded), not speckled by its neighbours
                    let part = &self.parts[holder[at(x as usize, y as usize, z as usize)]].shape;
                    let e = 0.7 / r;
                    let n = unit([
                        part.shade_d(add(p, [e, 0.0, 0.0])) - part.shade_d(sub(p, [e, 0.0, 0.0])),
                        part.shade_d(add(p, [0.0, e, 0.0])) - part.shade_d(sub(p, [0.0, e, 0.0])),
                        part.shade_d(add(p, [0.0, 0.0, e])) - part.shade_d(sub(p, [0.0, 0.0, e])),
                    ]);
                    // trim: only the bottom hem of trimmed cloth (bronze is an accent, not a border)
                    let edge = m.trimmed() && get(x, y, z - 1) != Some(m) && get(x, y, z + 1) == Some(m);
                    // the whole ramp, dark to light: deep darks anchor the figure, the lights are few
                    let ramp = if edge { &self.pal.trim } else { self.ramp(m) };
                    // shade from what hangs over it: the fringe on the brow, the chin on the neck, the head on the
                    // shoulders, the bib on the belly (solid voxels of another part above, and above toward the front)
                    let me = self.parts[holder[at(x as usize, y as usize, z as usize)]].shape.owner(holder[at(x as usize, y as usize, z as usize)]);
                    let mut above = 0;
                    for k in 1..=6 {
                        for dy in [0, 1, 2] {
                            let (ux, uy, uz) = (x, y + dy * k / 3, z + k);
                            if get(ux, uy, uz).is_some_and(|o| o != Mat::Gem) && { let o = holder[at(ux as usize, uy as usize, uz as usize)]; self.parts[o].shape.owner(o) != me } && get(ux, uy, uz) != Some(m) {
                                above += 1;
                                break;
                            }
                        }
                    }
                    let under = (above as f32 / 5.0).min(1.0) * if m == Mat::Skin { 0.1 } else { 0.2 };
                    // a fill light from the camera's side, as in the old games' upper-left-front light: the sun can
                    // stand behind a figure that faces us, and a face must still read (skin most of all)
                    let fill = match m { Mat::Skin => 0.3, Mat::Hair => 0.12, _ => 0.1 } * (0.5 + 0.5 * n[1].max(0.0));
                    // where two materials meet, a soft inner line (not on skin: a face stays clean)
                    let seam = !edge && !matches!(m, Mat::Bronze | Mat::Gem | Mat::Glass | Mat::Skin)
                        && [(1, 0, 0), (-1, 0, 0), (0, 0, -1)].iter().any(|&(a, b, c)| get(x + a, y + b, z + c).is_some_and(|o| o != m && o != Mat::Gem && o != Mat::Bronze));
                    // the surface itself, painted: strands in hair, folds in cloth, grain in leather, wear on metal
                    let hash = |a: i32, b: i32, c: i32| -> f32 {
                        let mut v = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA6B) ^ (c as u32).wrapping_mul(0xC2B2_AE35);
                        v ^= v >> 15;
                        v = v.wrapping_mul(0x2C1B_3C6D);
                        v ^= v >> 12;
                        (v & 0xffff) as f32 / 65535.0 - 0.5
                    };
                    // painted where the part is at rest, so the detail rides the limb and does not swim as it moves
                    let q = match part {
                        Shape::Moved(_, back) => back.apply(p),
                        _ => p,
                    };
                    let (qx, qy, qz) = ((q[0] * r + 64.0).floor() as i32, (q[1] * r + 64.0).floor() as i32, (q[2] * r).floor() as i32);
                    let rest_head = self.carry.inverse().apply(self.head);
                    let (dx, dy, dz) = (q[0] - rest_head[0], q[1] - rest_head[1], q[2] - rest_head[2]);
                    let tex = match m {
                        // strands run down from the crown: bands by the angle round the head, and a ring of shine
                        Mat::Hair => {
                            let a = dx.atan2(dy);
                            let strand = ((a * 7.0 + hash((a * 7.0 / 3.14) as i32, 0, 7) * 1.5).sin()) * 0.11;
                            let ring = if (dz - 2.2 - 0.5 * (a * 3.0).cos()).abs() < 0.7 && dy > -2.0 { 0.2 } else { 0.0 };
                            strand + ring
                        }
                        // soft folds across the cloth, slanting down
                        Mat::Shirt => ((q[0] * 1.5 + q[2] * 0.9).sin()) * 0.08,
                        Mat::Trousers => ((q[0] * 2.2).sin()) * 0.07 + hash(qx, qy, qz / 2) * 0.05,
                        // grain, and worn lighter where it bulges toward us
                        Mat::Apron => hash(qx / 2, qy, qz / 2) * 0.12 + if (q[2] * 1.4).sin() > 0.86 { -0.1 } else { 0.0 },
                        Mat::Boots | Mat::Gloves => hash(qx, qy, qz) * 0.08 - 0.1,
                        Mat::Iron => hash(qx, qy, qz) * 0.1 + if hash(qx / 2, qy / 2, qz / 2) > 0.38 { -0.12 } else { 0.0 },
                        Mat::Wood => ((q[2] * 2.6).sin()) * 0.08,
                        Mat::Bronze => hash(qx, qy, qz) * 0.08,
                        _ => 0.0,
                    };
                    // the light alone moves a surface through the three upper tones; the darkest is kept for what is painted
                    // darker: shade under things, seams, the dark of a strand or a fold
                    let lit = lit_std(n, LIGHT);
                    if !self.feats.is_empty() {
                        // the rebuilt folk (Heph 2026-12-19: "give me some nice shading"): see folk::tone
                        let e = 1.3 / r;
                        let n = unit([
                            part.shade_d(add(p, [e, 0.0, 0.0])) - part.shade_d(sub(p, [e, 0.0, 0.0])),
                            part.shade_d(add(p, [0.0, e, 0.0])) - part.shade_d(sub(p, [0.0, e, 0.0])),
                            part.shade_d(add(p, [0.0, 0.0, e])) - part.shade_d(sub(p, [0.0, 0.0, e])),
                        ]);
                        // how closed in the open side is: of the voxels within 2.5 out from the surface (along the
                        // normal), the share that is filled (0 on an open surface, more in a crease)
                        let (mut filled, mut seen) = (0, 0);
                        for dz in -3i32..=3 {
                            for dy in -3i32..=3 {
                                for dx in -3i32..=3 {
                                    let o = [dx as f32, dy as f32, dz as f32];
                                    let l = len(o);
                                    if l < 1.5 || l > 3.2 || crate::grow::dot(o, n) < 0.6 * l {
                                        continue;
                                    }
                                    seen += 1;
                                    if get(x + dx, y + dy, z + dz).is_some() {
                                        filled += 1;
                                    }
                                }
                            }
                        }
                        // metal: plate and anything wearing a steel or gold ramp (greaves, gauntlets, buckles)
                        let metal = m == Mat::Iron || *ramp == STEEL || *ramp == GOLD;
                        let t = folk::tone(m, n, filled as f32 / seen.max(1) as f32, above, q, metal);
                        s.set_lit(z, x, y, ramp, n, t.min(0.95));
                        if t >= 1.0 {
                            // a glint: the light's own colour, past the ramp
                            s.set(z, x, y, folk::GLINT);
                        }
                        continue;
                    }
                    let t = lit + (0.27 * (1.0 - lit)).max(0.0) + fill + tex - under - if seam { 0.1 } else { 0.0 };
                    s.set_lit(z, x, y, ramp, n, t);
                }
            }
        }
        // the face: each of its px on the frontmost skin of the head there, and the px behind it (the camera looks
        // down on the face and sees both)
        let (hx, hz) = ((self.head[0] * r + w as f32 * 0.5).floor() as i32, (self.head[2] * r).floor() as i32);
        let back = (self.head[1] * r + h as f32 * 0.5) as i32;
        let face = if res >= 2 { &self.face2 } else { &self.face };
        let up = FACE_UP * res as i32;
        // The camera looks down at about 40 degrees, so slices are drawn squashed together (three slices to about
        // two rows of screen): a face drawn one px a slice loses rows. Each row of the face is drawn over one and a
        // half slices instead, alternately two and one, which comes back to about one screen row each.
        for &(u, v, c) in face {
            let x = hx + u;
            // (a bigger, flatter head leaning back shows more slices to a screen row: one slice a row there)
            let step = if matches!(DESIGN.with(|d| d.get()).0, 14..=16) { 1.0 } else { 1.5 };
            let top = hz + up + (v as f32 * step).round() as i32;
            let bottom = hz + up + ((v - 1) as f32 * step).round() as i32 + 1;
            for z in bottom.min(top)..=top {
                if let Some(y) = (back..h as i32).rev().find(|&y| get(x, y, z).is_some()) {
                    for b in 0..2 {
                        if matches!(get(x, y - b, z), Some(Mat::Skin | Mat::Face)) {
                            s.set(z, x, y - b, c);
                        }
                    }
                }
            }
        }
        folk::paint(&self.feats, &mut s, &get, r);
        s
    }
}

fn ell(c: V3, r: V3, mat: Mat) -> Part {
    Part { shape: Shape::Ell(c, r), mat }
}
fn tube(a: V3, b: V3, ra: f32, rb: f32, mat: Mat) -> Part {
    Part { shape: Shape::Tube(a, b, ra, rb), mat }
}
fn boxy(c: V3, h: V3, r: f32, mat: Mat) -> Part {
    Part { shape: Shape::Boxy(c, h, r), mat }
}

/// The Smith (an original design in the spirit of the references): auburn hair in a high tail with a bronze ring,
/// goggles pushed up on the brow, a cream shirt with rolled sleeves under a leather apron edged in bronze, slate
/// trousers into heavy boots, big gloves, and an oversized hammer resting head down at the right side, a gem glowing
/// in its face.
pub fn smith(pose: &Pose) -> Figure {
    smith_as(pose, &CHIBI)
}

/// A build: how the body below the head is scaled (the head is the same size in every build), and whether the
/// finer things a bigger body has room for are put on.
#[derive(Clone, Copy)]
pub struct Build {
    /// Body height and width, times the figure as modelled.
    pub z: f32,
    pub xy: f32,
    /// A pose's shifts (bounce, sway) times this.
    pub shift: f32,
    pub detail: bool,
    /// Built for big readable motion (Heph 2026-12-18, after Capcom's fighters): 1 = bigger hands and feet, limbs
    /// that flare toward them, shoulders and hips set wider so there is air between the limbs and the body.
    pub bold: f32,
}
/// About two and a half heads: the 32 px figure.
pub const CHIBI: Build = Build { z: BODY_Z, xy: 1.0, shift: 1.0, detail: false, bold: 0.0 };
/// About four and a half heads on the same head (Heph 2026-12-18: twice the height, less chibi, new detail).
pub const TALL: Build = Build { z: 1.95, xy: 1.32, shift: 2.2, detail: true, bold: 0.0 };

/// The middle ground (Heph 2026-12-18): about three and a half heads, about 48 px.
pub const MID: Build = Build { z: 1.32, xy: 1.16, shift: 1.6, detail: true, bold: 1.0 };
/// The reference sheet's body (Heph 2026-12-19, "replicate some of the body shape cues"): slimmer, shoulders about
/// a head wide, nothing flared, longer straight legs under a big head.
/// Wider all round (Heph 2026-12-19: "widening the figures would give us more resolution to work with").
pub const WIDE: Build = Build { z: 1.38, xy: 1.3, shift: 1.6, detail: true, bold: 0.5 };
pub const SLIM: Build = Build { z: 1.38, xy: 1.06, shift: 1.6, detail: true, bold: 0.5 };

impl Build {
    /// Where the head's middle sits.
    fn head(&self) -> V3 {
        [0.0, 0.3, 20.0 * self.z + 7.2]
    }
}

/// How much bigger than life a bold build's hands are (0.25 until Heph 2026-12-18, having seen it played: "hands
/// can go back to their realistic size").
const HAND_GROW: f32 = 0.0;
/// The head's size times the figure as modelled (1.3 until Heph 2026-12-18: "head size can shrink by a third or so
/// (don't shorten hair)").
pub const HEAD_GROW: f32 = 0.9;
/// What hung below the chin when the head was 1.3 times its model still hangs as far: hair keeps its length.
const HAIR_GROW: f32 = 1.3;

/// Where a point of the head as modelled (`head` its middle) goes on a figure whose head's middle is `new_head`:
/// the head itself by HEAD_GROW, and whatever hangs below the chin as far down as it ever did.
pub fn on_head(v: V3, head: V3, new_head: V3) -> V3 {
    const CHIN: f32 = 4.0;
    let g = head_grow();
    let wide = if DESIGN.with(|d| d.get()).0 == 16 { WIDE_HEAD.with(|w| w.get()) } else { 1.0 };
    let d = sub(v, head);
    let z = g * d[2].max(-CHIN) + HAIR_GROW * (d[2] + CHIN).min(0.0);
    [new_head[0] + d[0] * g * wide, new_head[1] + d[1] * g, new_head[2] + z]
}
/// HEAD_GROW, or a bigger head for the candidates that try the reference's proportions (about a third of the
/// height).
pub fn head_grow() -> f32 {
    match DESIGN.with(|d| d.get()).0 {
        14..=16 => 1.15,
        _ => HEAD_GROW,
    }
}

pub fn smith_as(pose: &Pose, build: &Build) -> Figure {
    person(&SMITH, pose, build)
}

/// Every material's ramp for one character.
#[derive(Clone, Copy)]
pub struct Pal {
    pub skin: Ramp,
    pub hair: Ramp,
    /// The top (shirt, tunic, robe's body).
    pub top: Ramp,
    /// What is worn over (apron, robe's skirt, sash, scarf, cap).
    pub over: Ramp,
    pub legs: Ramp,
    pub boots: Ramp,
    /// Trim and small metal (buckles, rings, rims).
    pub trim: Ramp,
    /// Big metal (plate, blades, a hammer's head).
    pub metal: Ramp,
    pub wood: Ramp,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Hair {
    /// A high tail through a ring (the Smith).
    HighTail,
    /// Short and spiky.
    Short,
    /// Chin length, with a little tail at the nape.
    Bob,
    /// A big soft mop.
    Fluffy,
    /// Straight down the back, this many units long.
    Straight(f32),
    /// Two braids from behind the ears, this long.
    Braids(f32),
    /// Two braids tied high on the head with a ribbon each (twin tails), this long.
    HighBraids(f32),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Outfit {
    /// Shirt with rolled sleeves, leather apron, trousers into heavy boots.
    Smith,
    /// Plate: cuirass, pauldrons, vambraces, greaves.
    Plate,
    /// Close dark wraps, a scarf.
    Shinobi,
    /// A shrine maiden's white top with wide sleeves over a long pleated skirt.
    Miko,
    /// A long robe with wide sleeves, trimmed.
    Robe,
    /// A hunter's tunic and bracers, a quiver on the back.
    Leathers,
    /// A dancer's silks: bare arms with bangles, a short top, billowing trousers, trailing sashes.
    Silk,
    /// A jaunty doublet with puffed sleeves, a short skirted tunic, hose, a feathered cap.
    Jaunty,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    None,
    Hammer,
    /// A sword, and a shield on the other arm.
    Sword,
    Dagger,
    /// A shepherd's crook taller than she is, a bell-gem in the hook.
    Crook,
    /// A wand with a glowing tip.
    Wand,
    Bow,
    Flute,
    /// A big book carried at the side.
    Book,
    /// A short sword, and a tower shield on the other arm.
    Tower,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Hat {
    None,
    /// A scholar's square cap with a tassel.
    Scholar,
    /// A witch's hat: a wide brim, a tall cone bent over at the tip, a bright band.
    Witch,
    /// An open helm with a crest across it, ear to ear.
    Crest,
}

/// A character's look.
#[derive(Clone, Copy)]
pub struct Look {
    pub pal: Pal,
    pub iris: [[u8; 3]; 3],
    pub hair: Hair,
    pub outfit: Outfit,
    pub tool: Tool,
    pub goggles: bool,
    pub glasses: bool,
    pub mask: bool,
    pub hat: Hat,
}

pub const GOLD: Ramp = [[120, 72, 28], [196, 140, 40], [240, 196, 72], [255, 240, 160]];
/// Skins (Heph 2026-12-18: the Smith, Red Mage and Thief a bit darker, "not over the top": the Red Mage ruddier,
/// the Thief more golden; think South Asian and East Asian).
pub const TAN: Ramp = [[128, 74, 78], [178, 112, 94], [216, 154, 122], [240, 198, 164]];
pub const RUDDY: Ramp = [[112, 56, 60], [162, 90, 76], [200, 128, 100], [228, 172, 138]];
pub const GOLDEN: Ramp = [[132, 86, 70], [186, 130, 90], [226, 176, 122], [246, 214, 164]];
pub const MOCHA: Ramp = [[74, 44, 48], [120, 76, 64], [160, 108, 84], [196, 146, 112]];
pub const BLUE_BLACK: Ramp = [[14, 16, 34], [28, 34, 66], [48, 60, 104], [90, 110, 160]];
pub const STEEL: Ramp = [[52, 60, 84], [104, 118, 146], [170, 184, 204], [236, 244, 252]];
pub const PURPLE: Ramp = [[52, 24, 84], [98, 48, 140], [146, 84, 190], [196, 140, 230]];
pub const NIGHT: Ramp = [[14, 14, 22], [30, 30, 44], [52, 52, 72], [84, 86, 110]];
pub const BLONDE: Ramp = [[150, 98, 52], [206, 158, 72], [240, 206, 110], [255, 240, 170]];
pub const WHITE: Ramp = [[130, 134, 168], [190, 194, 214], [232, 234, 240], [255, 255, 255]];
pub const MIKO_RED: Ramp = [[92, 18, 36], [156, 30, 44], [208, 52, 52], [240, 104, 84]];
pub const ROBE_BLACK: Ramp = [[16, 12, 26], [34, 28, 50], [58, 48, 80], [92, 80, 120]];
pub const FOREST: Ramp = [[22, 52, 40], [40, 88, 56], [72, 128, 72], [124, 172, 96]];
pub const STRAWBERRY: Ramp = [[150, 70, 60], [214, 118, 90], [244, 170, 130], [255, 214, 180]];
/// The Monk's hair ribbons (she carries no wood, so they are painted from that slot).
pub const RIBBON: Ramp = [[110, 20, 36], [176, 34, 48], [222, 62, 66], [250, 130, 120]];
pub const SAFFRON: Ramp = [[140, 70, 20], [210, 130, 30], [244, 184, 60], [255, 226, 130]];
pub const SILK_PINK: Ramp = [[150, 90, 120], [214, 150, 176], [244, 196, 214], [255, 232, 240]];
pub const BROWN: Ramp = [[60, 36, 28], [102, 64, 40], [146, 98, 58], [190, 142, 92]];
pub const ROSE: Ramp = [[110, 30, 60], [176, 56, 88], [224, 100, 124], [250, 160, 170]];
pub const NAVY: Ramp = [[18, 22, 50], [32, 44, 90], [52, 72, 130], [90, 116, 170]];

const GREEN_EYES: [[u8; 3]; 3] = [[34, 84, 74], [56, 138, 104], [128, 204, 156]];
const BLUE_EYES: [[u8; 3]; 3] = [[30, 60, 130], [60, 120, 210], [140, 200, 250]];
const BROWN_EYES: [[u8; 3]; 3] = [[60, 34, 24], [120, 72, 40], [190, 130, 80]];
const VIOLET_EYES: [[u8; 3]; 3] = [[60, 30, 110], [120, 70, 190], [190, 150, 240]];
const AMBER_EYES: [[u8; 3]; 3] = [[110, 60, 20], [200, 130, 40], [250, 200, 110]];
const ROSE_EYES: [[u8; 3]; 3] = [[120, 40, 70], [200, 80, 110], [250, 160, 180]];

pub const SMITH: Look = Look {
    pal: Pal { skin: TAN, hair: AUBURN, top: CREAM, over: LEATHER, legs: SLATE, boots: DARK_LEATHER, trim: BRONZE, metal: IRON, wood: WOOD },
    iris: GREEN_EYES, hair: Hair::HighTail, outfit: Outfit::Smith, tool: Tool::Hammer, goggles: true, glasses: false, mask: false, hat: Hat::None,
};
/// Candidates for the other guilds (Heph 2026-12-18).
pub const FIGHTER: Look = Look {
    pal: Pal { skin: MOCHA, hair: BLUE_BLACK, top: NAVY, over: NAVY, legs: NAVY, boots: STEEL, trim: GOLD, metal: STEEL, wood: WOOD },
    iris: BLUE_EYES, hair: Hair::Short, outfit: Outfit::Plate, tool: Tool::Sword, goggles: false, glasses: false, mask: false, hat: Hat::None,
};
pub const THIEF: Look = Look {
    pal: Pal { skin: GOLDEN, hair: PURPLE, top: NIGHT, over: PURPLE, legs: NIGHT, boots: NIGHT, trim: IRON, metal: IRON, wood: DARK_LEATHER },
    iris: VIOLET_EYES, hair: Hair::Bob, outfit: Outfit::Shinobi, tool: Tool::Dagger, goggles: false, glasses: false, mask: true, hat: Hat::None,
};
pub const WHITE_MAGE: Look = Look {
    pal: Pal { skin: SKIN, hair: BLONDE, top: WHITE, over: MIKO_RED, legs: MIKO_RED, boots: WHITE, trim: GOLD, metal: GOLD, wood: BLONDE },
    iris: BLUE_EYES, hair: Hair::Braids(15.0), outfit: Outfit::Miko, tool: Tool::Crook, goggles: false, glasses: false, mask: false, hat: Hat::None,
};
pub const BLACK_MAGE: Look = Look {
    pal: Pal { skin: SKIN, hair: PURPLE, top: ROBE_BLACK, over: ROBE_BLACK, legs: ROBE_BLACK, boots: NIGHT, trim: GOLD, metal: GOLD, wood: DARK_LEATHER },
    iris: VIOLET_EYES, hair: Hair::Straight(13.0), outfit: Outfit::Robe, tool: Tool::Wand, goggles: false, glasses: true, mask: false, hat: Hat::Witch,
};
pub const GREEN_MAGE: Look = Look {
    pal: Pal { skin: SKIN, hair: BLONDE, top: FOREST, over: LEATHER, legs: DARK_LEATHER, boots: DARK_LEATHER, trim: BRONZE, metal: IRON, wood: SAFFRON },
    iris: GREEN_EYES, hair: Hair::Straight(19.0), outfit: Outfit::Leathers, tool: Tool::Bow, goggles: false, glasses: false, mask: false, hat: Hat::None,
};
pub const MONK: Look = Look {
    pal: Pal { skin: SKIN, hair: STRAWBERRY, top: SAFFRON, over: SILK_PINK, legs: SILK_PINK, boots: SAFFRON, trim: GOLD, metal: GOLD, wood: RIBBON },
    iris: ROSE_EYES, hair: Hair::HighBraids(23.0), outfit: Outfit::Silk, tool: Tool::None, goggles: false, glasses: false, mask: false, hat: Hat::None,
};
pub const BARD: Look = Look {
    pal: Pal { skin: SKIN, hair: BROWN, top: ROSE, over: FOREST, legs: CREAM, boots: DARK_LEATHER, trim: GOLD, metal: STEEL, wood: WOOD },
    iris: AMBER_EYES, hair: Hair::Fluffy, outfit: Outfit::Jaunty, tool: Tool::Flute, goggles: false, glasses: false, mask: false, hat: Hat::None,
};

pub const DEEP: Ramp = [[48, 28, 34], [84, 52, 48], [122, 80, 64], [160, 112, 88]];
pub const TEAL: Ramp = [[12, 52, 64], [20, 96, 104], [44, 148, 146], [110, 204, 190]];
pub const RED_PLATE: Ramp = [[90, 16, 28], [160, 32, 40], [214, 60, 52], [250, 130, 100]];
pub const SAGE: Look = Look {
    pal: Pal { skin: DEEP, hair: NIGHT, top: TEAL, over: TEAL, legs: TEAL, boots: NIGHT, trim: STEEL, metal: STEEL, wood: DARK_LEATHER },
    iris: AMBER_EYES, hair: Hair::Short, outfit: Outfit::Robe, tool: Tool::Book, goggles: false, glasses: false, mask: false, hat: Hat::Scholar,
};
pub const RED_MAGE: Look = Look {
    pal: Pal { skin: RUDDY, hair: BROWN, top: CREAM, over: LEATHER, legs: MIKO_RED, boots: RED_PLATE, trim: GOLD, metal: RED_PLATE, wood: WOOD },
    iris: BROWN_EYES, hair: Hair::Straight(8.0), outfit: Outfit::Plate, tool: Tool::Tower, goggles: false, glasses: false, mask: false, hat: Hat::Crest,
};

/// The Green Mage's eagle, frame `k` of 4 of its wingbeat: brown wings and back, a white head and tail, a gold beak.
pub fn eagle(k: usize) -> Figure {
    let flap = [1.6f32, 0.4, -1.2, 0.4][k % 4];
    let c = [0.0, 0.0, 5.0];
    let mut p = Vec::new();
    p.push(ell(add(c, [0.0, 4.3, 0.6]), [0.5, 0.8, 0.45], Mat::Bronze));
    p.push(ell(add(c, [0.0, 3.0, 0.9]), [1.3, 1.4, 1.2], Mat::Skin));
    p.push(ell(add(c, [0.0, -3.6, 0.0]), [1.6, 1.6, 0.5], Mat::Skin));
    for sx in [-1.0f32, 1.0] {
        p.push(tube(add(c, [sx * 1.2, 0.2, 0.3]), add(c, [sx * 4.4, -0.2, 0.3 + flap]), 1.6, 1.3, Mat::Hair));
        p.push(tube(add(c, [sx * 4.4, -0.2, 0.3 + flap]), add(c, [sx * 7.6, -1.0, 0.3 + flap * 1.9]), 1.3, 0.6, Mat::Hair));
    }
    p.push(ell(c, [1.7, 3.0, 1.5], Mat::Hair));
    Figure { parts: p, face: vec![], face2: vec![], feats: vec![], roots: vec![], head: [0.0, 0.0, -100.0], carry: Rigid::ID, hips: Rigid::ID, hands: [[0.0; 3]; 2], marks: [[0.0; 3]; 2], feet: [[0.0; 3]; 2], bones: vec![], pal: Pal { skin: WHITE, hair: BROWN, trim: GOLD, ..SMITH.pal } }
}

/// A person: `look` on the shared body and rig, in `pose`, at `build`.
thread_local! {
    /// A head and face design being tried out (0: the one in the game), and whether it is the man's version
    /// (Heph 2026-12-19: "different face and head design candidates, male and female"). `FACES=` in growexport.
    static DESIGN: std::cell::Cell<(u8, bool)> = const { std::cell::Cell::new((0, false)) };
}
thread_local! {
    /// How much longer and stronger than round two's the lower face is, in slices (candidates only).
    static CHIN: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}
pub fn set_chin(c: f32) {
    CHIN.with(|d| d.set(c));
}
thread_local! {
    /// How much wider than its size the wide design's head is (candidates only).
    static WIDE_HEAD: std::cell::Cell<f32> = const { std::cell::Cell::new(1.2) };
}
pub fn set_wide_head(k: f32) {
    WIDE_HEAD.with(|w| w.set(k));
}
pub fn set_design(style: u8, male: bool) {
    DESIGN.with(|d| d.set((style, male)));
}
pub const DESIGNS: [&str; 17] = ["now", "mana", "ghibli", "bead", "toriyama", "tactics", "soft-small", "soft-round", "soft-whites", "corner-soft", "corner-round", "clear", "clear-flat", "heart", "heart-big", "heart-slim", "wide"];

/// A candidate face, in final px (x from the middle line between px -1 and 0, rows down from the eye line).
fn design_face(style: u8, male: bool, iris: [[u8; 3]; 3], hair: Ramp, skin: Ramp) -> Vec<(i32, i32, [u8; 3])> {
    let brow = [(hair[0][0] as u16 * 2 / 3) as u8 + 20, (hair[0][1] as u16 * 2 / 3) as u8 + 14, (hair[0][2] as u16 * 2 / 3) as u8 + 16];
    let shade = [((skin[1][0] as u16 + skin[2][0] as u16) / 2) as u8, ((skin[1][1] as u16 + skin[2][1] as u16) / 2) as u8, ((skin[1][2] as u16 + skin[2][2] as u16) / 2) as u8];
    let soft = skin[1];
    let lip = [((skin[1][0] as u16 + MOUTH[0] as u16) / 2) as u8, ((skin[1][1] as u16 + MOUTH[1] as u16) / 2) as u8, ((skin[1][2] as u16 + MOUTH[2] as u16) / 2) as u8];
    let white = [250, 246, 240];
    let mix = |a: [u8; 3], b: [u8; 3], t: f32| [(a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as u8, (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as u8, (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as u8];
    // round two (Heph 2026-12-19: round one felt "too alien/mechanical"): nothing hard-edged or pure: the eye's
    // top is a warm dark, not the iris's blue; skin-shadow px round the eye and under the fringe; soft cheeks
    let dark = mix(iris[0], [52, 30, 36], 0.6);
    let lid = mix(skin[2], skin[1], 0.7);
    let cheek = mix(skin[2], BLUSH, 0.45);
    let softbrow = mix(brow, skin[1], 0.35);
    let offwhite = mix(white, skin[3], 0.5);
    // the left half (x <= -1); the right is its mirror
    let left: Vec<(i32, i32, [u8; 3])> = match (style, male) {
        // Mana: tall dark oval eyes with no whites, set wide; she has a blush, he a brow
        (1, false) => vec![(-3, 0, iris[0]), (-3, -1, iris[1]), (-4, -2, BLUSH), (-3, -2, BLUSH)],
        (1, true) => vec![(-4, 1, brow), (-3, 1, brow), (-3, 0, iris[0]), (-3, -1, iris[0])],
        // Ghibli: a white beside a round iris, a thin brow well above, a nose's shadow, a small soft mouth
        (2, false) => vec![(-4, 1, soft), (-3, 1, soft), (-4, 0, white), (-3, 0, iris[0]), (-2, 0, iris[0]), (-4, -1, white), (-3, -1, iris[1]), (-2, -1, iris[0]), (-4, -2, BLUSH), (-1, -2, shade)],
        (2, true) => vec![(-4, 1, brow), (-3, 1, brow), (-2, 1, brow), (-4, 0, white), (-3, 0, iris[0]), (-2, 0, iris[0]), (-1, -1, shade)],
        // Bead: one dark px an eye, far apart, on a rounder head; she has round cheeks, he a brow
        (3, false) => vec![(-3, 0, LASH), (-4, -1, BLUSH), (-3, -1, BLUSH)],
        (3, true) => vec![(-4, 1, brow), (-3, 1, brow), (-3, 0, LASH)],
        // Toriyama: hers big and round with a catchlight under a thin brow; his a slanted brow sitting right on
        // a narrow eye, a strong nose shadow
        (4, false) => vec![(-4, 1, soft), (-3, 1, soft), (-2, 1, soft), (-4, 0, iris[0]), (-3, 0, iris[0]), (-2, 0, iris[0]), (-4, -1, iris[1]), (-3, -1, SHINE), (-2, -1, iris[0]), (-3, -2, iris[2])],
        (4, true) => vec![(-4, 2, brow), (-4, 1, brow), (-3, 1, brow), (-2, 1, brow), (-2, 0, brow), (-4, 0, white), (-3, 0, iris[0]), (-1, -1, shade)],
        (6, false) => vec![(-4, 1, lid), (-3, 1, lid), (-3, 0, dark), (-3, -1, iris[1]), (-4, 0, lid), (-4, -2, cheek), (-3, -2, cheek)],
        (6, true) => vec![(-4, 1, softbrow), (-3, 1, softbrow), (-2, 1, softbrow), (-3, 0, dark), (-3, -1, iris[1]), (-1, -1, shade)],
        (7, false) => vec![(-4, 1, lid), (-3, 1, lid), (-2, 1, lid), (-3, 0, dark), (-2, 0, dark), (-3, -1, iris[1]), (-2, -1, iris[2]), (-4, 0, lid), (-4, -2, cheek), (-3, -2, cheek)],
        (7, true) => vec![(-4, 1, softbrow), (-3, 1, softbrow), (-2, 1, softbrow), (-3, 0, dark), (-2, 0, dark), (-3, -1, lid), (-2, -1, iris[1]), (-1, -1, shade)],
        (8, false) => vec![(-4, 1, lid), (-3, 1, lid), (-2, 1, lid), (-4, 0, offwhite), (-3, 0, dark), (-2, 0, dark), (-4, -1, offwhite), (-3, -1, iris[1]), (-2, -1, dark), (-4, -2, cheek)],
        (8, true) => vec![(-4, 1, softbrow), (-3, 1, softbrow), (-2, 1, softbrow), (-4, 0, offwhite), (-3, 0, dark), (-2, 0, iris[1]), (-1, -1, shade)],
        // I with the eye's outer top corner softened (Heph 2026-12-19: "softer outer-upper corners"): 9 the corner
        // px half way to skin and the lid line stopping short of it; 10 the corner px given back to the skin
        // altogether, shaded like the lid, so the eye's top slopes down outward
        (9, false) => vec![(-3, 1, lid), (-2, 1, lid), (-4, 0, mix(offwhite, lid, 0.6)), (-3, 0, dark), (-2, 0, dark), (-4, -1, offwhite), (-3, -1, iris[1]), (-2, -1, dark), (-4, -2, cheek)],
        (9, true) => vec![(-4, 1, mix(softbrow, skin[2], 0.5)), (-3, 1, softbrow), (-2, 1, softbrow), (-4, 0, mix(offwhite, lid, 0.6)), (-3, 0, dark), (-2, 0, iris[1]), (-1, -1, shade)],
        (10, false) => vec![(-3, 1, lid), (-2, 1, lid), (-4, 0, lid), (-3, 0, mix(dark, iris[1], 0.35)), (-2, 0, dark), (-4, -1, offwhite), (-3, -1, iris[1]), (-2, -1, dark), (-4, -2, cheek)],
        (10, true) => vec![(-3, 1, softbrow), (-2, 1, softbrow), (-4, 0, mix(softbrow, skin[2], 0.55)), (-3, 0, dark), (-2, 0, iris[1]), (-4, -1, mix(offwhite, skin[2], 0.5)), (-1, -1, shade)],
        // Heph 2026-12-19: "the shading confusing what does and doesnt count as eye". 11: the eye is only white,
        // iris and its dark top; nothing shaded touches it; the rounded corner is the eye's own shape (the top row
        // stops short); his brow sits a clear row above. 12: the same, and the skin round the eyes painted one
        // flat tone so the body's shading does not run through them.
        (11 | 12, false) => vec![(-3, 0, dark), (-2, 0, dark), (-4, -1, offwhite), (-3, -1, iris[1]), (-2, -1, dark), (-4, -3, mix(skin[2], BLUSH, 0.3))],
        (11 | 12, true) => vec![(-4, 2, brow), (-3, 2, brow), (-2, 2, brow), (-4, 0, offwhite), (-3, 0, dark), (-2, 0, iris[1]), (-1, -2, shade)],
        // the reference's recipe on a heart face: each eye two px wide and three rows tall (a dark top, the iris,
        // its light lower half), set close, nothing shaded round them; a soft band under the fringe a row clear of
        // the eyes; a hint of mouth
        (13..=15, false) => vec![(-3, 0, dark), (-2, 0, dark), (-3, -1, iris[0]), (-2, -1, iris[1]), (-4, -2, mix(skin[2], BLUSH, 0.25))],
        (13..=15, true) => vec![(-4, 2, softbrow), (-3, 2, softbrow), (-2, 2, softbrow), (-3, 0, dark), (-2, 0, dark), (-3, -1, iris[0]), (-2, -1, iris[1])],
        // wider figures (Heph 2026-12-19: "You tend towards geometrically ... Square or triangular eyes"; "widening
        // the figures would give us more resolution"): two crisp rows: a dark top two px wide
        // over a three-px iris, so the outer top corner is open and nothing is smudged; a light on the inside
        (16, _) => {
            let eye = std::env::var("EYE").unwrap_or_default();
            // (Heph 2026-12-19: "try more whites, but try at least a 2x2px iris"): w1 a white on the outside,
            // w2 a white either side; a dark top over the whole eye, its outer corner left open
            let mut e = if eye == "w1" {
                vec![(-3, 0, dark), (-2, 0, dark), (-4, -1, white), (-3, -1, iris[0]), (-2, -1, iris[1]), (-4, -2, white), (-3, -2, iris[1]), (-2, -2, iris[2])]
            } else if eye == "w2" {
                vec![(-4, 0, dark), (-3, 0, dark), (-2, 0, dark), (-5, -1, white), (-4, -1, iris[0]), (-3, -1, iris[1]), (-2, -1, white), (-5, -2, white), (-4, -2, iris[1]), (-3, -2, iris[2]), (-2, -2, white)]
            } else if eye == "2" {
                vec![(-3, 0, dark), (-2, 0, dark), (-3, -1, iris[0]), (-2, -1, iris[1])]
            } else {
                vec![(-3, 0, dark), (-2, 0, dark), (-4, -1, iris[0]), (-3, -1, iris[1]), (-2, -1, mix(iris[2], white, 0.4))]
            };
            if male {
                e.extend([(-4, 2, softbrow), (-3, 2, softbrow), (-2, 2, softbrow)]);
            } else {
                e.push((-5, -3, mix(skin[2], BLUSH, 0.25)));
            }
            e
        }
        // Tactics: two-px tall eyes with a light on top, no nose, no mouth
        (5, false) => vec![(-3, 0, iris[1]), (-2, 0, iris[0]), (-3, -1, iris[0]), (-2, -1, iris[0])],
        (_, _) => vec![(-3, 1, brow), (-2, 1, brow), (-3, 0, iris[0]), (-2, 0, iris[0]), (-3, -1, iris[0])],
    };
    let mut f = Vec::new();
    if (13..=16).contains(&style) && !male {
        for x in -5..=4 {
            f.push((x, 2, mix(skin[2], skin[1], 0.6)));
        }
    }
    if style == 12 {
        let flat = mix(skin[3], skin[2], 0.3);
        for z in [-2, -1, 0, 1] {
            for x in -5..=4 {
                f.push((x, z, flat));
            }
        }
    }
    f.extend(left.iter().copied());
    f.extend(left.iter().map(|&(x, z, c)| (-1 - x, z, c)));
    match (style, male) {
        (1, false) => f.push((0, -3, MOUTH)),
        (1, true) => f.extend([(-1, -3, lip), (0, -3, lip)]),
        (2, false) => f.extend([(-1, -3, MOUTH), (0, -3, MOUTH)]),
        (2, true) => f.extend([(-1, -3, lip), (0, -3, lip), (1, -3, lip)]),
        (3, false) => f.push((0, -2, MOUTH)),
        (3, true) => f.push((0, -2, lip)),
        (4, false) => f.push((0, -3, MOUTH)),
        (4, true) => f.extend([(-1, -3, lip), (0, -3, lip)]),
        (6..=16, false) => f.push((0, -3, mix(lip, MOUTH, 0.5))),
        (6..=16, true) => f.extend([(-1, -3, lip), (0, -3, lip)]),
        _ => {}
    }
    f
}

pub fn person(look: &Look, pose: &Pose, build: &Build) -> Figure {
    // the rebuilt folk stand in for the old body at the adult build (Heph 2026-12-19: "toss it back into the build");
    // OLD_FOLK=1 brings the old body back
    if DESIGN.with(|d| d.get().0) == 0 && build.z == MID.z && build.xy == MID.xy && std::env::var("OLD_FOLK").is_err() {
        if let Some(kit) = folk::kit_of(look) {
            return folk::folk_as(kit, look, pose);
        }
    }
    use Outfit as O;
    let outfit = look.outfit;
    let head = [0.0, 0.3, 26.4];
    let (design, male) = DESIGN.with(|d| d.get());
    // the head's half-sizes by design: (the game's), round and big, a taller oval, a small ball, wide cheeks, a block
    let hr = match (design, male) {
        (1, _) => [5.9, 4.7, 5.2],
        (2, false) => [4.6, 4.0, 5.0],
        (2, true) => [4.7, 4.1, 5.3],
        (3, _) => [4.6, 4.2, 4.3],
        (4, false) => [5.5, 4.2, 4.5],
        (4, true) => [5.0, 4.2, 4.9],
        (5, _) => [5.0, 4.3, 4.9],
        _ => [5.2, 4.2, 4.6],
    };
    // how much higher than the game's the hairline sits, how long the fringe hangs (1: as in the game), and how
    // many rows higher the features are drawn (a higher hairline leaves room to lift them off the chin)
    let (open, bang, lift) = match design {
        1 => (1.0f32, 0.7f32, 0),
        2 => (2.2, 0.35, 0),
        3 => (1.0, 0.6, 0),
        4 => (1.6, 0.55, 0),
        6..=12 => (1.6, 0.5, 0),
        13..=16 => (1.6, 0.45, 0),
        _ => (0.0, 1.0, 0),
    };
    let mut p = Vec::new();
    if look.goggles {
        // goggles pushed up on the brow, their strap round the head above the ears
        for sx in [-1.0f32, 1.0] {
            p.push(ell([sx * 1.7, head[1] + 2.9, head[2] + 4.6], [1.0, 0.8, 0.85], Mat::Glass));
            p.push(ell([sx * 1.7, head[1] + 2.7, head[2] + 4.5], [1.35, 0.95, 1.15], Mat::Bronze));
        }
        p.push(Part {
            shape: Shape::And(Box::new(Shape::Ell(head, add(hr, [0.55, 0.55, 0.55]))), Box::new(Shape::Boxy([0.0, 0.0, head[2] + 4.4], [9.0, 9.0, 0.55], 0.0))),
            mat: Mat::Bronze,
        });
    }
    match look.hat {
        Hat::Scholar => {
            // a flat square board on a close cap, a tassel hanging from its corner
            p.push(tube([3.4, head[1] + 2.6, head[2] + 6.6], [4.4, head[1] + 2.8, head[2] + 3.2], 0.45, 0.6, Mat::Bronze));
            p.push(boxy([0.0, head[1] - 0.2, head[2] + 6.6], [4.6, 4.4, 0.5], 0.2, Mat::Apron));
            p.push(ell([0.0, head[1] - 0.4, head[2] + 4.6], [4.0, 3.6, 2.0], Mat::Apron));
        }
        Hat::Witch => {
            // (the band is only a line where the crown meets the brim: Heph 2026-12-18)
            let z = head[2] + 3.6;
            p.push(tube([0.6, head[1] - 2.4, z + 6.4], [2.2, head[1] - 4.6, z + 9.2], 1.7, 0.5, Mat::Trousers));
            p.push(tube([0.0, head[1] - 0.6, z + 1.0], [0.6, head[1] - 2.4, z + 6.4], 4.2, 1.7, Mat::Trousers));
            p.push(tube([0.0, head[1] - 0.6, z + 0.5], [0.0, head[1] - 0.6, z + 1.0], 4.5, 4.4, Mat::Bronze));
            p.push(ell([0.0, head[1] - 0.4, z], [8.2, 7.6, 0.7], Mat::Trousers));
        }
        Hat::Crest => {
            // a brush crest from ear to ear on an open helm with a bright brow band
            p.push(boxy([0.0, head[1] - 0.6, head[2] + 7.4], [5.6, 0.9, 1.6], 0.5, Mat::Trousers));
            p.push(Part {
                shape: Shape::And(Box::new(Shape::Ell(head, add(hr, [0.9, 0.9, 0.9]))), Box::new(Shape::Boxy([0.0, 0.0, head[2] + 3.6], [9.0, 9.0, 0.6], 0.0))),
                mat: Mat::Bronze,
            });
            p.push(Part {
                shape: Shape::And(Box::new(Shape::Ell(add(head, [0.0, -0.6, 0.6]), add(hr, [0.8, 0.7, 0.9]))), Box::new(Shape::Boxy([0.0, -3.0, head[2] + 6.0], [9.0, 6.4, 2.6], 0.0))),
                mat: Mat::Iron,
            });
        }
        Hat::None => {}
    }
    if outfit == O::Jaunty {
        // a soft cap set aslant, a long feather swept back from it
        p.push(tube([2.6, head[1] + 0.5, head[2] + 5.6], [5.4, head[1] - 4.6, head[2] + 8.6], 0.55, 0.2, Mat::Shirt));
        p.push(ell([0.8, head[1] - 0.2, head[2] + 5.0], [4.6, 4.0, 1.5], Mat::Apron));
    }
    if outfit == O::Shinobi {
        // a headband, its ends loose behind
        p.push(Part {
            shape: Shape::And(Box::new(Shape::Ell(head, add(hr, [0.5, 0.5, 0.5]))), Box::new(Shape::Boxy([0.0, 0.0, head[2] + 3.4], [9.0, 9.0, 0.6], 0.0))),
            mat: Mat::Apron,
        });
        for dx in [-0.8f32, 0.9] {
            p.push(tube([dx, head[1] - 4.6, head[2] + 3.2], [dx * 2.4, head[1] - 6.6, head[2] - 0.6 + dx], 0.6, 0.3, Mat::Apron));
        }
    }
    match look.hair {
        Hair::HighTail => {
            // a ring high at the back, then the hair rising and falling behind in a thick tapering lock
            let ring = [0.0, head[1] - 3.6, head[2] + 3.4];
            p.push(tube(add(ring, [-0.5, 0.0, 0.0]), add(ring, [0.5, -0.9, 0.5]), 1.5, 1.5, Mat::Bronze));
            let tail = [add(ring, [0.0, -0.8, 0.6]), add(ring, [0.0, -3.0, 1.4]), add(ring, [0.3, -4.6, -1.0]), add(ring, [0.6, -5.0, -5.0]), add(ring, [0.3, -4.4, -9.0]), add(ring, [-0.2, -3.6, -12.0])];
            let radii = [1.5, 2.1, 2.2, 1.9, 1.4, 0.6];
            for k in 0..if pose.tail { tail.len() - 1 } else { 1 } {
                for dx in [-0.9f32, 0.9] {
                    let spread = 1.0 + 0.6 * k as f32 / tail.len() as f32;
                    p.push(tube(add(tail[k], [dx * spread, 0.0, 0.0]), add(tail[k + 1], [dx * spread * 1.1, 0.0, 0.0]), radii[k] * 1.15, radii[k + 1] * 1.15, Mat::Hair));
                }
            }
        }
        Hair::Short => {
            // spikes up and back from the crown
            for (x, y, up) in [(-2.6f32, -1.0f32, 2.2f32), (0.0, 0.6, 2.8), (2.6, -1.0, 2.2), (-1.4, -3.0, 2.0), (1.6, -3.2, 1.8), (0.0, -4.4, 0.6)] {
                p.push(tube([x * 0.8, head[1] + y * 0.8, head[2] + 4.0], [x * 1.3, head[1] + y * 1.4 - 0.6, head[2] + 4.6 + up], 1.5, 0.3, Mat::Hair));
            }
        }
        Hair::Bob => {
            // a little tail tied at the nape
            p.push(tube([0.0, head[1] - 4.6, head[2] - 1.0], [0.0, head[1] - 6.6, head[2] - 4.6], 1.2, 0.4, Mat::Hair));
            p.push(ell([0.0, head[1] - 4.7, head[2] - 0.8], [1.0, 0.9, 0.8], Mat::Apron));
        }
        Hair::Fluffy => {
            for (x, y, z, r) in [(-3.6f32, 0.6f32, 3.4f32, 2.6f32), (3.6, 0.6, 3.4, 2.6), (0.0, 1.6, 4.6, 2.6), (-4.6, -1.6, 1.0, 2.4), (4.6, -1.6, 1.0, 2.4), (0.0, -3.6, 3.0, 3.2), (-2.4, -3.2, 0.0, 2.4), (2.4, -3.2, 0.0, 2.4), (0.0, -0.6, 5.6, 2.8)] {
                p.push(ell([x, head[1] + y, head[2] + z], [r, r, r * 0.9], Mat::Hair));
            }
        }
        Hair::Straight(len) => {
            // a smooth curtain down the back, parted to fall behind the shoulders
            for dx in [-2.4f32, 0.0, 2.4] {
                // (hung as spring chains instead when the pose drops the baked tail)
                let len = if pose.tail { len } else { 2.0 };
                p.push(tube([dx, head[1] - 3.2, head[2] + 1.0], [dx * 1.15, head[1] - 3.9, head[2] - len], 2.3, 1.5, Mat::Hair));
            }
        }
        Hair::Braids(len) => {
            // two braids from behind the ears: beads of hair down to a tie
            for sx in [-1.0f32, 1.0] {
                // (hung as spring chains instead when the pose drops the baked tail: only the top bead stays)
                let n = (len / 1.5) as usize;
                for k in 0..if pose.tail { n } else { 1 } {
                    let t = k as f32 / n as f32;
                    let c = [sx * (5.2 + 0.5 * t), head[1] - 1.4 + 0.4 * t, head[2] - 2.0 - len * t];
                    p.push(ell(c, [1.25 - 0.35 * t + if k % 2 == 0 { 0.2 } else { 0.0 }, 1.2 - 0.3 * t, 1.0], Mat::Hair));
                }
                if pose.tail {
                    p.push(ell([sx * 5.7, head[1] - 1.0, head[2] - 2.0 - len], [0.8, 0.8, 0.7], Mat::Bronze));
                    p.push(ell([sx * 5.7, head[1] - 1.0, head[2] - 3.2 - len], [0.7, 0.7, 0.9], Mat::Hair));
                }
            }
        }
        Hair::HighBraids(_) => {}
    }
    if let Hair::HighBraids(len) = look.hair {
        // Heph 2026-12-18: "her braids need to feel more connected to her head, maybe a hairpiece/tie/ribbon at
        // the root of each one"; "try high braids". Twin tails: a knot of hair high on each side of the crown,
        // bound with a red ribbon whose bow stands up and whose ends hang; the braid falls from the knot.
        for sx in [-1.0f32, 1.0] {
            let knot = [sx * 4.5, head[1] - 1.4, head[2] + 3.5];
            p.push(ell(knot, [1.9, 1.8, 1.7], Mat::Hair));
            let tie = add(knot, [sx * 1.2, -0.1, -0.5]);
            p.push(ell(tie, [1.5, 1.6, 1.0], Mat::Wood));
            // the bow's two loops, and its two ends
            p.push(ell(add(tie, [sx * 0.2, 1.3, 1.2]), [0.9, 1.1, 1.0], Mat::Wood));
            p.push(ell(add(tie, [sx * 0.2, -1.4, 1.2]), [0.9, 1.1, 1.0], Mat::Wood));
            p.push(tube(add(tie, [sx * 0.6, -0.9, -0.3]), add(tie, [sx * 1.5, -1.9, -3.4]), 0.6, 0.35, Mat::Wood));
            let n = (len / 1.5) as usize;
            for k in 0..if pose.tail { n } else { 1 } {
                let t = k as f32 / n as f32;
                let c = [sx * (6.3 + 0.3 * t), head[1] - 1.5 + 0.4 * t, head[2] + 1.6 - (len + 5.0) * t];
                p.push(ell(c, [1.25 - 0.35 * t + if k % 2 == 0 { 0.2 } else { 0.0 }, 1.2 - 0.3 * t, 1.0], Mat::Hair));
            }
            if pose.tail {
                p.push(ell([sx * 6.6, head[1] - 1.1, head[2] - 3.4 - len], [0.8, 0.8, 0.7], Mat::Bronze));
                p.push(ell([sx * 6.6, head[1] - 1.1, head[2] - 4.6 - len], [0.7, 0.7, 0.9], Mat::Hair));
            }
        }
    }
    // bangs: locks hanging over the brow, and longer ones down past the cheeks
    for (x, down, fwd) in [(-4.2f32, 3.2f32, 0.0f32), (-2.2, 1.6, 0.3), (0.0, 1.3, 0.4), (2.2, 1.7, 0.3), (4.2, 3.1, 0.0)] {
        let a = [x * 0.8, head[1] + 2.6, head[2] + 4.2 + open * 0.6];
        // (a candidate design's man wears his fringe shorter, so his brow shows)
        let down = down * bang * if design > 0 && male { 0.6 } else { 1.0 };
        p.push(tube(a, [x, head[1] + 3.9 + fwd, a[2] - down], 1.1 * (0.6 + 0.4 * bang), 0.35, Mat::Hair));
    }
    let side = match look.hair {
        Hair::Short => 2.0,
        Hair::Bob | Hair::Straight(_) => 6.4,
        _ => 4.4,
    };
    for sx in [-1.0f32, 1.0] {
        p.push(tube([sx * 5.4, head[1] - 1.2, head[2] + 2.5], [sx * 5.6, head[1] - 0.8, head[2] - side], 1.2, 0.45, Mat::Hair));
    }
    // the hair's mass: the head grown a little, up and back, with the face left open in front
    p.push(Part {
        shape: Shape::Cut(
            Box::new(Shape::Ell(add(head, [0.0, -0.5, 0.8]), add(hr, [1.0, 0.8, 0.6]))),
            Box::new(Shape::Boxy([0.0, head[1] + 4.0, head[2] - 2.0 + open * 0.5], [5.0, 3.0, 3.6 + open * 0.5], 1.2)),
        ),
        mat: Mat::Hair,
    });
    p.push(ell(head, hr, Mat::Skin));
    // the face: a flatter, wide front on the round head, so both eyes sit on it facing us; the chin small
    match (design, male) {
        (0, _) => p.push(ell([0.0, head[1] + 1.6, head[2] - 1.0], [4.3, 2.9, 3.4], Mat::Skin)),
        // full round cheeks low on the face
        (1, _) => p.push(ell([0.0, head[1] + 1.6, head[2] - 1.4], [4.8 + 0.2 * male as u8 as f32, 3.0, 3.3], Mat::Skin)),
        // an oval tapering to a soft chin; his is longer with a jaw
        (2, false) => {
            p.push(ell([0.0, head[1] + 1.6, head[2] - 0.8], [4.0, 2.9, 3.4], Mat::Skin));
            p.push(ell([0.0, head[1] + 2.2, head[2] - 3.9], [1.9, 1.7, 1.5], Mat::Skin));
        }
        (2, true) => {
            p.push(ell([0.0, head[1] + 1.6, head[2] - 0.8], [4.1, 2.9, 3.6], Mat::Skin));
            p.push(boxy([0.0, head[1] + 1.5, head[2] - 3.6], [2.9, 2.2, 1.5], 1.0, Mat::Skin));
        }
        (3, _) => p.push(ell([0.0, head[1] + 1.5, head[2] - 0.6], [4.2, 3.1, 3.4], Mat::Skin)),
        // wide at the cheekbones, a small pointed chin; his squared off
        (4, false) => {
            p.push(ell([0.0, head[1] + 1.6, head[2] - 0.6], [4.7, 2.9, 3.0], Mat::Skin));
            p.push(ell([0.0, head[1] + 2.3, head[2] - 3.5], [1.5, 1.5, 1.6], Mat::Skin));
        }
        (4, true) => {
            p.push(ell([0.0, head[1] + 1.6, head[2] - 0.6], [4.4, 2.9, 3.2], Mat::Skin));
            p.push(boxy([0.0, head[1] + 1.6, head[2] - 3.4], [3.8, 2.3, 1.7], 0.6, Mat::Skin));
        }
        // round two: the game's head, a little chin for her, a jaw for him
        (6..=16, false) => {
            let c = CHIN.with(|c| c.get());
            p.push(ell([0.0, head[1] + 1.6, head[2] - 1.0 - c * 0.4], [4.3, 2.9, 3.4 + c * 0.4], Mat::Skin));
            // the jaw's sides running down to a chin that comes forward
            p.push(ell([0.0, head[1] + 1.9, head[2] - 3.0 - c * 0.5], [3.0 + c * 0.2, 2.2, 1.6 + c * 0.3], Mat::Skin));
            p.push(ell([0.0, head[1] + 2.2 + c * 0.25, head[2] - 3.7 - c], [1.8 + c * 0.25, 1.6 + c * 0.15, 1.4 + c * 0.2], Mat::Skin));
        }
        (6..=16, true) => {
            let c = CHIN.with(|c| c.get());
            p.push(ell([0.0, head[1] + 1.6, head[2] - 1.0 - c * 0.4], [4.3, 2.9, 3.5 + c * 0.4], Mat::Skin));
            p.push(boxy([0.0, head[1] + 1.5 + c * 0.2, head[2] - 3.5 - c * 0.5], [3.1 + c * 0.25, 2.2 + c * 0.1, 1.5 + c * 0.5], 0.9, Mat::Skin));
            p.push(boxy([0.0, head[1] + 2.3 + c * 0.3, head[2] - 4.4 - c], [1.9 + c * 0.2, 1.5, 0.9 + c * 0.2], 0.6, Mat::Skin));
        }
        // a heart: a broad flat front, wide at the cheeks, narrowing to a small chin (his blunter), in the flat face
        // material
        (13..=16, _) => {
            p.push(ell([0.0, head[1] + 1.7, head[2] - 0.4], [4.8, 2.7, 2.8], Mat::Face));
            let tip = if male { 1.6 } else { 0.9 };
            p.push(tube([0.0, head[1] + 1.9, head[2] - 1.2], [0.0, head[1] + 2.4, head[2] - 3.9], 4.0, tip, Mat::Face));
        }
        (_, false) => p.push(ell([0.0, head[1] + 1.6, head[2] - 1.2], [4.2, 2.9, 3.7], Mat::Skin)),
        (_, true) => {
            p.push(ell([0.0, head[1] + 1.6, head[2] - 1.2], [4.3, 2.9, 3.6], Mat::Skin));
            p.push(boxy([0.0, head[1] + 1.4, head[2] - 3.7], [3.0, 2.2, 1.3], 0.8, Mat::Skin));
        }
    }
    // ears peeking out at the sides
    for sx in [-1.0f32, 1.0] {
        p.push(ell([sx * 4.4, head[1] + 0.2, head[2] - 0.4], [0.8, 0.9, 1.2], Mat::Skin));
    }
    let mut bones = vec![HEAD; p.len()];
    // tag what was pushed since the last tag as riding `bone`
    macro_rules! tag {
        ($b:expr) => {
            while bones.len() < p.len() {
                bones.push($b);
            }
        };
    }
    if build.detail && outfit == O::Smith {
        // what a taller body has room for: the apron's straps over the shoulders, a pocket on its skirt with a
        // stud, a pouch on the belt at the right hip, leather patches on the knees
        for sx in [-1.0f32, 1.0] {
            p.push(tube([sx * 1.6, 2.2, 18.3], [sx * 2.5, 0.6, 19.6], 0.4, 0.4, Mat::Apron));
        }
        tag!(TORSO);
        p.push(ell([1.0, 3.25, 11.0], [0.3, 0.25, 0.22], Mat::Bronze));
        p.push(boxy([1.0, 3.0, 10.4], [1.0, 0.3, 0.75], 0.2, Mat::Boots));
        p.push(ell([3.2, 1.6, 11.9], [0.35, 0.3, 0.25], Mat::Bronze));
        p.push(boxy([3.1, 1.0, 11.4], [0.8, 0.8, 0.8], 0.3, Mat::Apron));
        tag!(PELVIS);
        p.push(ell([-2.2, 1.6, 7.4], [1.2, 0.7, 0.9], Mat::Apron));
        tag!(SHIN_L);
        p.push(ell([2.2, 1.6, 7.4], [1.2, 0.7, 0.9], Mat::Apron));
        tag!(SHIN_R);
    }
    if matches!(outfit, O::Shinobi | O::Leathers) {
        // a scarf or hood's collar round the neck, an end trailing behind
        p.push(ell([0.0, 0.3, 20.4], [2.7, 2.3, 1.0], Mat::Apron));
        if outfit == O::Shinobi {
            p.push(tube([-1.6, -1.6, 20.2], [-3.2, -4.4, 15.0], 0.9, 0.4, Mat::Apron));
        }
        tag!(TORSO);
    }
    if outfit == O::Leathers {
        // a quiver slung across the back, fletchings showing over the shoulder
        for dx in [-0.5f32, 0.4] {
            p.push(ell([2.6 + dx, -2.9, 21.6 + dx], [0.4, 0.4, 0.8], Mat::Shirt));
        }
        p.push(tube([-1.8, -2.6, 13.6], [2.4, -2.8, 20.6], 1.1, 1.2, Mat::Apron));
        tag!(TORSO);
    }
    if outfit == O::Silk && pose.tail {
        // sashes trailing from the hips
        for (sx, back) in [(-1.0f32, -1.0f32), (1.0, -1.6)] {
            p.push(tube([sx * 2.8, back, 12.4], [sx * 4.6, back - 2.4, 5.0], 0.9, 0.35, Mat::Shirt));
        }
        tag!(PELVIS);
    }
    p.push(tube([0.0, 0.0, 19.8], [0.0, 0.2, 22.4], 1.2, 1.2, Mat::Skin));
    tag!(TORSO);
    let hh = [8.0, 3.2, 3.0];
    let (sw, hw) = (0.9 * build.bold, 0.6 * build.bold);
    let shaped = design == 16;
    let hand = [5.4 + sw, 1.5, 12.0];
    let lhand = [-5.3 - sw, 1.1, 12.2];
    match look.tool {
        Tool::Hammer => {
            // an iron head lying on the ground at the right, long way across, bands near its ends and a gem in the
            // face turned out; the haft up into the right hand
            p.push(ell([hh[0], hh[1] + 2.85, hh[2] + 0.1], [1.0, 0.6, 1.0], Mat::Gem));
            for sx in [-1.0f32, 1.0] {
                p.push(boxy([hh[0] + sx * 2.5, hh[1], hh[2]], [0.5, 2.95, 2.95], 0.5, Mat::Bronze));
            }
            p.push(boxy(hh, [3.9, 2.6, 2.6], 0.8, Mat::Iron));
        }
        Tool::Sword => {
            // point down and a little forward: pommel, grip, a broad guard, the blade
            p.push(ell(add(hand, [0.0, -0.3, 1.9]), [0.7, 0.7, 0.7], Mat::Bronze));
            p.push(boxy(add(hand, [0.0, 0.6, -1.6]), [2.0, 0.5, 0.45], 0.2, Mat::Bronze));
            p.push(tube(add(hand, [0.0, 0.7, -1.8]), add(hand, [0.0, 2.6, -10.6]), 0.95, 0.35, Mat::Iron));
        }
        Tool::Dagger => {
            p.push(boxy(add(hand, [0.0, 0.5, -1.4]), [1.1, 0.4, 0.35], 0.2, Mat::Iron));
            p.push(tube(add(hand, [0.0, 0.6, -1.6]), add(hand, [0.0, 1.6, -5.6]), 0.7, 0.25, Mat::Iron));
        }
        Tool::Crook => {
            // a staff from the ground to over her head, curling forward into a hook; a bell-gem hangs in it
            p.push(ell(add(hand, [1.0, 4.4, 16.6]), [0.75, 0.75, 0.9], Mat::Gem));
            let top = add(hand, [0.0, 0.2, 18.0]);
            for (a, b) in [([0.0f32, 0.0f32, 0.0f32], [0.0f32, 1.2f32, 1.9f32]), ([0.0, 1.2, 1.9], [0.0, 2.8, 1.7]), ([0.0, 2.8, 1.7], [0.0, 3.6, 0.2])] {
                p.push(tube(add(top, add(a, [1.0, 2.0, 0.0])), add(top, add(b, [1.0, 2.0, 0.0])), 0.8, 0.7, Mat::Wood));
            }
            p.push(tube(add(hand, [1.0, 2.2, -11.4]), add(top, [1.0, 2.0, 0.0]), 0.8, 0.8, Mat::Wood));
            p.push(tube(add(hand, [1.0, 2.2, 13.4]), add(hand, [1.0, 2.2, 14.4]), 1.05, 1.05, Mat::Bronze));
        }
        Tool::Wand => {
            p.push(ell(add(hand, [0.0, 2.9, 4.9]), [1.0, 1.0, 1.0], Mat::Gem));
            p.push(tube(add(hand, [0.0, 2.3, 3.9]), add(hand, [0.0, 2.6, 4.4]), 0.7, 0.7, Mat::Bronze));
            p.push(tube(add(hand, [0.0, -0.3, -0.8]), add(hand, [0.0, 2.6, 4.4]), 0.5, 0.35, Mat::Wood));
        }
        Tool::Bow => {
            // a recurve held upright at its middle
            let pts = [[0.0f32, -0.6f32, 8.6f32], [0.0, 1.0, 6.6], [0.0, 2.2, 3.4], [0.0, 2.5, 0.0], [0.0, 2.2, -3.4], [0.0, 1.0, -6.6], [0.0, -0.6, -8.6]];
            for w in pts.windows(2) {
                p.push(tube(add(hand, add(w[0], [1.2, 0.6, 0.0])), add(hand, add(w[1], [1.2, 0.6, 0.0])), 0.75, 0.75, Mat::Wood));
            }
            p.push(tube(add(hand, [0.0, 2.3, -1.0]), add(hand, [0.0, 2.3, 1.0]), 0.75, 0.75, Mat::Apron));
        }
        Tool::Book => {
            // a thick book hanging in the hand: pages between covers, a clasp
            p.push(ell(add(hand, [0.0, 1.9, -2.4]), [0.45, 0.4, 0.45], Mat::Bronze));
            p.push(boxy(add(hand, [0.0, 0.4, -2.4]), [0.7, 1.9, 2.4], 0.1, Mat::Shirt));
            p.push(boxy(add(hand, [0.0, 0.5, -2.4]), [1.1, 1.8, 2.6], 0.2, Mat::Wood));
        }
        Tool::Tower => {
            p.push(ell(add(hand, [0.0, -0.3, 1.9]), [0.7, 0.7, 0.7], Mat::Bronze));
            p.push(boxy(add(hand, [0.0, 0.6, -1.4]), [1.5, 0.5, 0.45], 0.2, Mat::Bronze));
            p.push(tube(add(hand, [0.0, 0.7, -1.6]), add(hand, [0.0, 2.0, -7.6]), 1.1, 0.5, Mat::Bronze));
        }
        Tool::Flute => {
            p.push(tube(add(hand, [0.0, 0.2, 1.4]), add(hand, [0.0, 1.6, -6.4]), 0.5, 0.45, Mat::Iron));
        }
        Tool::None => {}
    }
    tag!(TOOL);
    // hands (gloved for those who work with them), cuffs
    let gloved = matches!(outfit, O::Smith | O::Plate | O::Shinobi | O::Leathers);
    p.push(ell(hand, mul([1.65, 1.65, 1.6], 1.0 + HAND_GROW * build.bold), if gloved { Mat::Gloves } else { Mat::Skin }));
    tag!(LOWER_R);
    if look.tool == Tool::Sword {
        // the shield on the left forearm: a round face with a boss and a rim
        p.push(ell(add(lhand, [-0.8, 2.7, 2.0]), [1.0, 0.6, 1.0], Mat::Bronze));
        p.push(Part { shape: Shape::Cut(Box::new(Shape::Ell(add(lhand, [-0.8, 1.9, 2.0]), [3.7, 0.75, 4.1])), Box::new(Shape::Ell(add(lhand, [-0.8, 1.9, 2.0]), [3.0, 2.0, 3.4]))), mat: Mat::Bronze });
        p.push(ell(add(lhand, [-0.8, 1.9, 2.0]), [3.5, 0.7, 3.9], Mat::Iron));
    }
    if look.tool == Tool::Tower {
        // the tower shield on the left arm: a tall curved board, a boss and bands of trim
        // (Heph 2026-12-18: "make her shield huge, like, tower shield size": from her ankles to her chin)
        // carried as a scutum is (Heph 2026-12-18: "how would someone actually carry a shield like that?"): one
        // grip behind the boss, in the middle of the board, the arm hanging straight like carrying a case, so
        // the board stands before the hand and the weight is on the shoulder
        let c = add(lhand, [-0.4, 2.5, -1.0]);
        // a slab, not a sheet (Heph: "too flat"): thick board, heavier rim standing proud of it, a fat boss,
        // and the two edges swept back so it reads as curved round her
        p.push(ell(add(c, [0.0, 1.7, 1.0]), [1.9, 1.1, 1.9], Mat::Bronze));
        for dz in [-9.3f32, 9.3] {
            p.push(boxy(add(c, [0.0, 0.2, dz]), [5.3, 1.8, 0.8], 0.3, Mat::Bronze));
        }
        for dx in [-4.7f32, 4.7] {
            p.push(boxy(add(c, [dx, -0.5, 0.0]), [0.7, 1.9, 9.6], 0.3, Mat::Bronze));
        }
        p.push(boxy(add(c, [0.0, 1.0, 1.0]), [0.6, 0.8, 6.4], 0.2, Mat::Bronze));
        p.push(boxy(c, [3.2, 1.4, 10.0], 0.6, Mat::Iron));
        for dx in [-3.6f32, 3.6] {
            p.push(boxy(add(c, [dx, -0.6, 0.0]), [1.5, 1.4, 10.0], 0.6, Mat::Iron));
        }
    }
    p.push(ell(lhand, mul([1.6, 1.6, 1.55], 1.0 + HAND_GROW * build.bold), if gloved { Mat::Gloves } else { Mat::Skin }));
    tag!(LOWER_L);
    if look.tool == Tool::Hammer {
        p.push(tube([hh[0] - 0.8, hh[1] - 0.3, hh[2] + 2.0], add(hand, [-0.3, -0.2, 2.4]), 0.65, 0.6, Mat::Wood));
        p.push(ell(add(hand, [-0.35, -0.25, 2.8]), [0.75, 0.75, 0.6], Mat::Bronze));
        tag!(TOOL);
    }
    // arms: (cuff at the wrist, forearm material and its radii wrist to elbow, sleeve material, shoulder's size)
    let (cuff, fore, fr, sleeve, puff) = match outfit {
        O::Smith => (true, Mat::Skin, (1.0, 1.1), Mat::Shirt, 1.7),
        O::Plate => (true, Mat::Iron, (1.25, 1.4), Mat::Shirt, 2.5),
        O::Shinobi => (false, Mat::Apron, (1.05, 1.15), Mat::Shirt, 1.6),
        O::Miko | O::Robe => (false, Mat::Shirt, (2.3, 1.4), Mat::Shirt, 1.8),
        O::Leathers => (false, Mat::Apron, (1.2, 1.25), Mat::Shirt, 1.7),
        O::Silk => (true, Mat::Skin, (0.95, 1.05), Mat::Skin, 1.3),
        O::Jaunty => (true, Mat::Skin, (1.0, 1.1), Mat::Shirt, 2.4),
    };
    for (sx, w, lower, upper) in [(1.0f32, hand, LOWER_R, UPPER_R), (-1.0, lhand, LOWER_L, UPPER_L)] {
        if cuff {
            p.push(tube(add(w, [-sx * 0.2, -0.3, 1.2]), add(w, [-sx * 0.3, -0.4, 2.2]), 1.35, 1.3, Mat::Bronze));
        }
        let elbow = [sx * (4.8 + sw), 0.1, 15.6];
        if shaped {
            // a slim wrist, the forearm swelling toward the elbow
            p.push(tube(add(w, [-sx * 0.3, -0.4, 2.0]), elbow, fr.0 * 0.75, fr.1 * 0.95, fore));
            p.push(ell(add(elbow, [sx * 0.1, 0.2, -1.4]), [fr.1 * 1.05, fr.1 * 1.0, 1.5], fore));
        } else {
            p.push(tube(add(w, [-sx * 0.3, -0.4, 2.0]), elbow, fr.0 + 0.4 * build.bold, fr.1, fore));
        }
        tag!(lower);
        if sleeve != Mat::Skin {
            p.push(tube(elbow, add(elbow, [0.0, 0.0, 0.8]), 1.5, 1.5, sleeve));
        } else {
            // a bangle above the elbow
            p.push(tube(add(elbow, [0.0, 0.0, 1.0]), add(elbow, [0.0, 0.0, 1.6]), 1.3, 1.3, Mat::Bronze));
        }
        if shaped {
            // the upper arm narrow at the elbow, a round shoulder over it
            p.push(tube(add(elbow, [0.0, 0.0, 0.6]), [sx * (3.9 + sw * 0.8), 0.0, 18.6], 1.0, 1.35, sleeve));
            p.push(ell([sx * (4.1 + sw * 0.8), 0.0, 17.6], [1.45, 1.35, 1.6], sleeve));
        } else {
            p.push(tube(add(elbow, [0.0, 0.0, 0.6]), [sx * (3.9 + sw * 0.8), 0.0, 18.6], 1.2, 1.3, sleeve));
        }
        if outfit == O::Plate {
            // a pauldron with a bright rim
            p.push(tube([sx * (4.0 + sw * 0.8), 0.0, 17.6], [sx * (4.2 + sw * 0.8), 0.0, 18.0], 2.5, 2.5, Mat::Bronze));
        }
        p.push(ell([sx * (3.6 + sw * 0.7) + if outfit == O::Plate { sx * 0.5 } else { 0.0 }, 0.0, 18.8], [puff, puff, puff * 0.88], if outfit == O::Plate { Mat::Iron } else { sleeve }));
        tag!(upper);
    }
    if outfit == O::Smith {
        // charms on the belt at the left hip: two short cords with a bead each
        for (k, dx) in [(0, -3.0f32), (1, -2.3)] {
            let top = [dx, 1.9, 12.0];
            let end = [dx - 0.2, 2.3, 9.6 - k as f32 * 0.9];
            p.push(ell(end, [0.6, 0.6, 0.7], if k == 0 { Mat::Gem } else { Mat::Bronze }));
            p.push(tube(top, end, 0.3, 0.3, Mat::Bronze));
        }
        tag!(PELVIS);
        // the apron: a narrow bib on the chest and a short skirt from the belt to above the knee
        p.push(boxy([0.0, 2.2, 17.0], [1.9, 0.5, 1.5], 0.4, Mat::Apron));
        tag!(TORSO);
        p.push(boxy([0.0, 2.55, 10.9], [2.6, 0.5, 2.0], 0.4, Mat::Apron));
        tag!(PELVIS);
    }
    if outfit == O::Plate {
        // the cuirass: a bright breastplate with a crest of trim, tassets at the hips
        p.push(boxy([0.0, 2.3, 17.6], [0.5, 0.3, 1.3], 0.2, Mat::Bronze));
        p.push(ell([0.0, 0.3, 17.0], [3.6, 2.6, 2.9], Mat::Iron));
        tag!(TORSO);
        for sx in [-1.0f32, 1.0] {
            p.push(boxy([sx * 2.3, 1.2, 10.9], [1.4, 1.5, 1.5], 0.5, Mat::Iron));
        }
        if look.tool == Tool::Tower {
            // a skirt of leather strips under the tassets
            p.push(tube([0.0, 0.0, 12.2], [0.0, 0.0, 8.2], 3.3, 4.2, Mat::Apron));
        }
        tag!(PELVIS);
    }
    if outfit == O::Miko {
        // the white top crossed over a red collar, a big bow at the back of the waist
        p.push(tube([-1.6, 1.6, 19.6], [0.9, 2.3, 15.6], 0.5, 0.5, Mat::Apron));
        p.push(tube([1.6, 1.6, 19.6], [-0.2, 2.3, 17.0], 0.5, 0.5, Mat::Apron));
        for sx in [-1.0f32, 1.0] {
            p.push(ell([sx * 2.2, -2.6, 13.6], [2.0, 0.9, 1.5], Mat::Apron));
        }
        tag!(TORSO);
    }
    if outfit == O::Jaunty {
        // a vest open over the doublet, a short skirted hem
        for sx in [-1.0f32, 1.0] {
            p.push(boxy([sx * 2.2, 1.4, 16.6], [1.0, 1.2, 2.6], 0.5, Mat::Apron));
        }
        tag!(TORSO);
        p.push(tube([0.0, 0.0, 12.4], [0.0, 0.0, 9.4], 3.3, 4.3, Mat::Shirt));
        tag!(PELVIS);
    }
    if outfit == O::Leathers {
        // a leather jerkin's skirt in tabs, a strap across the chest
        p.push(tube([-2.6, 1.8, 19.4], [2.4, 1.9, 14.4], 0.5, 0.5, Mat::Apron));
        tag!(TORSO);
        p.push(tube([0.0, 0.0, 12.4], [0.0, 0.0, 8.8], 3.3, 4.0, Mat::Apron));
        tag!(PELVIS);
    }
    // skirts to the ankle: a pleated hakama, a robe
    match outfit {
        O::Miko => {
            p.push(tube([0.0, 0.0, 13.2], [0.0, 0.0, 2.6 + 1.6 * pose.lift], 3.0 + 0.4 * build.bold, 5.0 + 1.3 * build.bold + 1.8 * pose.lift, Mat::Trousers));
            tag!(PELVIS);
        }
        O::Robe => {
            // a sash of trim down the front, a trimmed hem (the engine's trim lines the bottom of `over`)
            p.push(boxy([0.0, 3.3 - 1.6 * pose.blow, 9.6], [0.5, 0.9, 5.2], 0.2, Mat::Bronze));
            p.push(tube([0.0, 0.0, 13.2], [0.0, -4.5 * pose.blow, 1.8 + 2.6 * pose.lift + 1.2 * pose.blow], 3.0 + 0.4 * build.bold, 4.8 + 1.3 * build.bold + 1.6 * pose.lift, Mat::Apron));
            tag!(PELVIS);
        }
        _ => {}
    }
    // belt (a sash for some) with a buckle, round the waist
    p.push(boxy([0.0, 2.45, 12.8], [0.9, 0.4, 0.75], 0.2, Mat::Bronze));
    p.push(Part { shape: Shape::And(Box::new(Shape::Ell([0.0, 0.0, 12.8], [3.25, 2.4, 3.0])), Box::new(Shape::Boxy([0.0, 0.0, 12.8], [9.0, 9.0, 0.7], 0.0))), mat: Mat::Apron });
    tag!(PELVIS);
    // torso: chest, a narrow waist (bare at the midriff for the dancer); then the hips
    p.push(ell([0.0, 0.0, 17.4], [3.2 + sw * 0.6, 2.2, 2.4], Mat::Shirt));
    p.push(ell([0.0, 0.0, 14.6], [2.5, 1.9, 1.8], if outfit == O::Silk { Mat::Skin } else { Mat::Shirt }));
    tag!(TORSO);
    p.push(ell([0.0, 0.0, 11.9], [3.2, 2.2, 1.7], Mat::Trousers));
    tag!(PELVIS);
    // legs: apart, a little baggy at the knee (billowing for the dancer), into the boots (greaves for plate)
    let (baggy, shin_mat, band) = match outfit {
        O::Silk => (1.5, Mat::Trousers, true),
        O::Plate => (1.1, Mat::Iron, true),
        O::Smith => (1.0, Mat::Trousers, true),
        _ => (1.0, Mat::Trousers, false),
    };
    // feet (Heph 2026-12-18): big hands on everyone, but big feet only on the boys and the solid girls; the light
    // girls (monk, white mage, thief) should barely register as having feet at all
    let (big, flare) = match outfit {
        O::Shinobi | O::Miko | O::Silk => (1.0 - 0.42 * build.bold, 0.0),
        O::Leathers => (1.0, 0.0),
        _ => (1.0 + 0.25 * build.bold, 0.35 * build.bold),
    };
    for (sx, thigh, shin, foot) in [(-1.0f32, THIGH_L, SHIN_L, FOOT_L), (1.0, THIGH_R, SHIN_R, FOOT_R)] {
        let hip = [sx * (1.7 + hw * 0.6), 0.0, 11.6];
        let knee = [sx * (2.2 + hw), 0.4, 7.6];
        let fx = sx * (2.4 + hw * 1.2);
        let ankle = [fx, 0.0, 4.6];
        p.push(ell([fx, 1.0 * big, 1.3 * big], [1.7 * big, 2.6 * big, 1.35 * big], Mat::Boots));
        tag!(foot);
        if band {
            p.push(tube(ankle, add(ankle, [0.0, 0.0, 0.5]), 1.75, 1.75, Mat::Bronze));
        }
        if outfit == O::Silk {
            // slippers: the trousers gathered at the ankle
            p.push(tube([fx, 0.2, 2.6], add(ankle, [0.0, 0.0, 0.8]), 1.0, 2.3 + 0.4 * build.bold, Mat::Trousers));
        } else {
            p.push(tube([fx, 0.2, 1.4], ankle, 1.6 * big.min(1.0) + flare, 1.65 * big.min(1.0) + flare, if outfit == O::Plate { Mat::Iron } else { Mat::Boots }));
        }
        if shaped && outfit != O::Silk {
            // a shin that swells into the calf behind and narrows to the ankle
            p.push(tube(knee, add(ankle, [0.0, 0.0, 0.8]), 1.35 * baggy, (1.0 * big.min(1.0) + flare) * baggy, shin_mat));
            p.push(ell(add(knee, [sx * 0.2, -0.5, -1.2]), [1.6 * baggy, 1.5 * baggy, 1.6], shin_mat));
        } else {
            p.push(tube(knee, add(ankle, [0.0, 0.0, 0.8]), 1.8 * baggy, (1.45 * big.min(1.0) + flare) * baggy, shin_mat));
        }
        tag!(shin);
        if outfit == O::Plate {
            p.push(ell(add(knee, [0.0, 0.9, 0.2]), [1.4, 1.0, 1.2], Mat::Bronze));
            tag!(shin);
        }
        if shaped && outfit != O::Silk {
            // a thigh full at the hip, tapering to a narrow knee
            p.push(tube(hip, knee, 2.0 * baggy, 1.3 * baggy, Mat::Trousers));
            p.push(ell(add(hip, [sx * 0.5, 0.3, -1.6]), [1.9 * baggy, 1.8 * baggy, 2.0], Mat::Trousers));
        } else {
            p.push(tube(hip, knee, 1.6 * baggy, 1.8 * baggy, Mat::Trousers));
        }
        tag!(thigh);
    }
    // chibi: the head a size up and set lower, the body shorter (about three heads in all)
    let new_head = build.head();
    let grow = head_grow();
    let squash = |v: V3| [v[0] * build.xy, v[1] * build.xy, v[2] * build.z];
    let pose = &Pose { shift: mul(pose.shift, build.shift), ..*pose };
    // A pose that says nothing of the chest has its waist's bend shared up the spine, so every lean, twist and
    // crouch is a curve and not a hinge at the hips (Heph 2026-12-18, after the Monk: "Now do everybody").
    let mut curled = *pose;
    // round two: the head tipped back, so the face looks up at the camera and fills more of the head
    if design >= 6 {
        curled.turn[HEAD][0] += 0.3;
    }
    if curled.turn[CHEST] == [0.0; 3] {
        for j in 0..3 {
            curled.turn[CHEST][j] = 0.5 * pose.turn[TORSO][j];
            curled.turn[TORSO][j] = 0.62 * pose.turn[TORSO][j];
        }
    }
    let pose = &curled;
    // what sits above the waist rides the chest
    for (q, bone) in p.iter().zip(bones.iter_mut()) {
        if *bone == TORSO && q.shape.middle()[2] > 15.6 {
            *bone = CHEST;
        }
    }
    let mut pivots = [[0.0f32; 3]; BONES];
    pivots[CHEST] = squash([0.0, 0.0, 16.0]);
    pivots[PELVIS] = squash([0.0, 0.0, 11.9]);
    pivots[TORSO] = squash([0.0, 0.0, 13.0]);
    pivots[HEAD] = squash([0.0, 0.2, 20.0]);
    pivots[UPPER_R] = squash([3.6 + sw * 0.7, 0.0, 18.8]);
    pivots[UPPER_L] = squash([-3.6 - sw * 0.7, 0.0, 18.8]);
    pivots[LOWER_R] = squash([4.8 + sw, 0.1, 15.6]);
    pivots[LOWER_L] = squash([-4.8 - sw, 0.1, 15.6]);
    pivots[THIGH_R] = squash([1.7 + hw * 0.6, 0.0, 11.6]);
    pivots[THIGH_L] = squash([-1.7 - hw * 0.6, 0.0, 11.6]);
    pivots[SHIN_R] = squash([2.2 + hw, 0.4, 7.6]);
    pivots[SHIN_L] = squash([-2.2 - hw, 0.4, 7.6]);
    pivots[FOOT_R] = squash([2.4 + hw * 1.2, 0.0, 4.6]);
    pivots[FOOT_L] = squash([-2.4 - hw * 1.2, 0.0, 4.6]);
    pivots[TOOL] = squash(hand);
    let moves = bone_moves(pose, &pivots);
    let parts = p
        .into_iter()
        .zip(bones)
        .map(|(q, bone)| {
            let shape = if bone == HEAD {
                q.shape.map(&|v| on_head(v, head, new_head), [grow; 3])
            } else {
                q.shape.map(&squash, [build.xy, build.xy, build.z])
            };
            Part { shape: Shape::Moved(Box::new(shape), moves[bone].inverse()), mat: q.mat }
        })
        .collect();
    let mut face = if design == 0 { mood_face(look.iris, pose.mood) } else { design_face(design, male, look.iris, look.pal.hair, look.pal.skin).into_iter().map(|f| (f.0, f.1 + lift - (f.1 <= -3 && CHIN.with(|c| c.get()) >= 1.5) as i32, f.2)).collect() };
    if look.glasses {
        // round rims over the eyes and a bridge between, a glint on one lens
        let rim = look.pal.trim[2];
        for x in [-5, -4, -3] {
            for (xx, z) in [(x, 1), (x, -3)] {
                face.retain(|f| !(f.0 == xx && f.1 == z || f.0 == -1 - xx && f.1 == z));
                face.push((xx, z, rim));
                face.push((-1 - xx, z, rim));
            }
        }
        for x in [-2, -1, 0, 1] {
            face.push((x, 0, rim));
        }
        for z in [0, -1, -2] {
            face.push((-6, z, rim));
            face.push((5, z, rim));
        }
    }
    if look.mask {
        // a cloth over the nose and mouth
        face.retain(|f| f.1 > -3);
        for z in [-3, -4, -5] {
            for x in -5..=4 {
                face.push((x, z, look.pal.over[if z == -3 { 2 } else { 1 }]));
            }
        }
    }
    // the smaller head is narrower than the face was drawn for: each eye (and what goes with it) moves a px inward
    if HEAD_GROW < 1.1 && design == 0 {
        for f in face.iter_mut() {
            f.0 += if f.0 <= -2 { 1 } else if f.0 >= 1 { -1 } else { 0 };
        }
    }
    let face2 = anime_face2(look.iris, [222, 120, 96]);
    let j = |b: usize| moves[b].apply(pivots[b]);
    let (hand_r, hand_l) = (moves[LOWER_R].apply(squash(hand)), moves[LOWER_L].apply(squash(lhand)));
    let (toe_r, toe_l) = (moves[FOOT_R].apply(squash([2.4, 2.6, 0.6])), moves[FOOT_L].apply(squash([-2.4, 2.6, 0.6])));
    let crown = moves[HEAD].apply(add(new_head, [0.0, 0.0, 5.0]));
    let skeleton = vec![
        (j(PELVIS), j(CHEST)), (j(CHEST), j(HEAD)), (j(HEAD), crown), (j(UPPER_L), j(UPPER_R)), (j(THIGH_L), j(THIGH_R)),
        (j(UPPER_R), j(LOWER_R)), (j(LOWER_R), hand_r), (j(UPPER_L), j(LOWER_L)), (j(LOWER_L), hand_l),
        (j(THIGH_R), j(SHIN_R)), (j(SHIN_R), j(FOOT_R)), (j(FOOT_R), toe_r), (j(THIGH_L), j(SHIN_L)), (j(SHIN_L), j(FOOT_L)), (j(FOOT_L), toe_l),
    ];
    Figure { parts, face, face2, bones: skeleton, head: moves[HEAD].apply(new_head), carry: moves[HEAD], hips: moves[PELVIS], hands: [moves[LOWER_R].apply(squash(hand)), moves[LOWER_L].apply(squash(lhand))], marks: [moves[TOOL].apply(squash(add(hand, [0.0, 2.0, -7.6]))), moves[LOWER_L].apply(squash(add(lhand, [-0.4, 2.5, -1.0])))], feet: [moves[FOOT_R].apply(squash([2.4, 1.0, 1.5])), moves[FOOT_L].apply(squash([-2.4, 1.0, 1.5]))], pal: look.pal, feats: vec![], roots: vec![] }
}

/// How much the body below the head is shortened (chibi: about two and a half heads in all).
const BODY_Z: f32 = 0.72;

/// The Smith's moves, as poses: `idle(k)` of 4 (breathing, the hammer resting) and `walk(k)` of 8 (the hammer
/// slung on her back).
pub fn idle(k: usize) -> Pose {
    let a = k as f32 / 4.0 * std::f32::consts::TAU;
    let mut p = Pose::default();
    let breath = a.sin();
    p.shift = [0.0, 0.0, 0.25 * (breath - 1.0)];
    p.turn[TORSO] = [0.03 * breath, 0.0, 0.0];
    p.turn[HEAD] = [-0.04 * breath, 0.03 * breath, 0.0];
    p.turn[UPPER_L] = [0.05 * breath, -0.05, 0.0];
    // knees give a little as the body sinks
    for (t, s) in [(THIGH_L, SHIN_L), (THIGH_R, SHIN_R)] {
        p.turn[t] = [0.06 * (1.0 - breath), 0.0, 0.0];
        p.turn[s] = [-0.1 * (1.0 - breath), 0.0, 0.0];
    }
    p
}

pub fn walk(k: usize) -> Pose {
    let a = k as f32 / 8.0 * std::f32::consts::TAU;
    let (s, c) = a.sin_cos();
    let mut p = Pose::default();
    // down as the feet are apart, up as one passes the other
    p.shift = [0.0, 0.0, 0.7 * c.abs() - 0.7];
    p.turn[TORSO] = [0.1, 0.0, 0.12 * s];
    p.turn[HEAD] = [-0.06, 0.0, -0.1 * s];
    // legs swing opposite; a knee bends while its leg swings through
    p.turn[THIGH_L] = [0.5 * s, 0.0, 0.0];
    p.turn[THIGH_R] = [-0.5 * s, 0.0, 0.0];
    p.turn[SHIN_L] = [-0.9 * c.max(0.0) - 0.1, 0.0, 0.0];
    p.turn[SHIN_R] = [-0.9 * (-c).max(0.0) - 0.1, 0.0, 0.0];
    p.turn[FOOT_L] = [0.4 * c.max(0.0), 0.0, 0.0];
    p.turn[FOOT_R] = [0.4 * (-c).max(0.0), 0.0, 0.0];
    // arms swing against the legs, elbows bent
    p.turn[UPPER_L] = [-0.45 * s, -0.08, 0.0];
    p.turn[UPPER_R] = [0.45 * s, 0.08, 0.0];
    p.turn[LOWER_L] = [0.5, 0.0, 0.0];
    p.turn[LOWER_R] = [0.5, 0.0, 0.0];
    p.tool_on = TORSO;
    p.tail = false;
    // the hammer slung across her back, head up behind the left shoulder
    p.turn[TOOL] = SLUNG;
    p
}

/// A ready stance, frame `k` of 6 (after the fighting-game references Heph gave: feet wide and turned out, knees
/// bent, weight low and bouncing, the body turned three quarters with the head still facing us, one hand forward,
/// the hammer resting back on the other shoulder).
pub fn ready(k: usize) -> Pose {
    let a = k as f32 / 6.0 * std::f32::consts::TAU;
    let b = a.sin();
    let mut p = Pose::default();
    // the bounce: the knees pump, the chest follows a beat behind, the head and front hand last (overlap)
    let late = (a - 0.9).sin();
    let later = (a - 1.8).sin();
    p.shift = [0.0, 0.0, -0.9 + 0.45 * b];
    let bend = 0.42 - 0.12 * b;
    p.turn[PELVIS] = [0.0, 0.0, 0.25];
    p.turn[TORSO] = [-0.12 + 0.04 * late, 0.06, 0.3];
    p.turn[HEAD] = [0.1 - 0.04 * later, -0.1, -0.5];
    p.turn[THIGH_R] = [bend + 0.15, 0.6, 0.0];
    p.turn[THIGH_L] = [bend - 0.1, -0.65, 0.0];
    p.turn[SHIN_R] = [-2.0 * bend, -0.3, 0.0];
    p.turn[SHIN_L] = [-2.0 * bend + 0.1, 0.33, 0.0];
    p.turn[FOOT_R] = [bend - 0.1, -0.3, 0.5];
    p.turn[FOOT_L] = [bend - 0.1, 0.32, -0.5];
    // the front hand out, open, bobbing late; the hammer back over the right shoulder
    p.turn[UPPER_L] = [0.95 + 0.06 * later, -0.25, 0.0];
    p.turn[LOWER_L] = [0.75 + 0.1 * later, 0.0, 0.0];
    p.turn[UPPER_R] = [-0.35, 0.45, 0.0];
    p.turn[LOWER_R] = [2.1 + 0.05 * late, 0.0, 0.0];
    p.turn[TOOL] = [2.3 + 0.06 * later, 0.0, 0.0];
    p
}

fn blend(a: &Pose, b: &Pose, t: f32) -> Pose {
    let mut p = *a;
    for i in 0..BONES {
        for j in 0..3 {
            p.turn[i][j] = a.turn[i][j] + (b.turn[i][j] - a.turn[i][j]) * t;
        }
    }
    for j in 0..3 {
        p.shift[j] = a.shift[j] + (b.shift[j] - a.shift[j]) * t;
    }
    p.blow = a.blow + (b.blow - a.blow) * t;
    p.lift = a.lift + (b.lift - a.lift) * t;
    p
}

/// The hammer swing, frame `k` of 10 (the kata template: anticipation, a fast strike, a held impact, recovery):
/// from the ready stance she sinks and coils back, rises with the hammer overhead, brings it down in front in one
/// frame, holds the crouch on the blow, and comes back up.
pub fn swing(k: usize) -> Pose {
    let rest = ready(0);
    // coiled: sunk on the back leg, chest turned away, the hammer hanging far behind
    let mut coil = rest;
    coil.shift = [0.0, -0.6, -1.5];
    coil.turn[TORSO] = [0.22, 0.1, 0.7];
    coil.turn[HEAD] = [0.0, -0.1, -0.8];
    coil.turn[UPPER_R] = [-0.9, 0.5, 0.0];
    coil.turn[LOWER_R] = [1.9, 0.0, 0.0];
    coil.turn[TOOL] = [3.0, 0.0, 0.0];
    coil.turn[UPPER_L] = [1.3, -0.3, 0.0];
    coil.turn[LOWER_L] = [0.4, 0.0, 0.0];
    // the top: up on her toes, the arm straight up, the hammer overhead
    let mut top = rest;
    top.shift = [0.0, 0.3, 0.9];
    top.turn[TORSO] = [0.12, 0.0, 0.2];
    top.turn[HEAD] = [0.15, 0.0, -0.3];
    top.turn[UPPER_R] = [2.7, 0.15, 0.0];
    top.turn[LOWER_R] = [0.25, 0.0, 0.0];
    top.turn[TOOL] = [0.3, 0.0, 0.0];
    top.turn[UPPER_L] = [0.5, -0.5, 0.0];
    for (t, s, f) in [(THIGH_R, SHIN_R, FOOT_R), (THIGH_L, SHIN_L, FOOT_L)] {
        top.turn[t][0] = 0.1;
        top.turn[s][0] = -0.15;
        top.turn[f][0] = -0.35;
    }
    // the blow: folded forward over bent knees, the arm down in front, the hammer's head on the ground
    let mut blow = rest;
    blow.shift = [0.0, 0.8, -2.4];
    blow.turn[PELVIS] = [0.0, 0.0, -0.1];
    blow.turn[TORSO] = [-0.55, 0.0, -0.35];
    blow.turn[HEAD] = [0.3, 0.0, 0.3];
    blow.turn[UPPER_R] = [1.25, -0.2, 0.0];
    blow.turn[LOWER_R] = [0.15, 0.0, 0.0];
    blow.turn[TOOL] = [-0.35, 0.0, 0.0];
    blow.turn[UPPER_L] = [-0.9, -0.5, 0.0];
    blow.turn[LOWER_L] = [0.6, 0.0, 0.0];
    for (t, s, f, w) in [(THIGH_R, SHIN_R, FOOT_R, 1.0f32), (THIGH_L, SHIN_L, FOOT_L, -1.0)] {
        blow.turn[t] = [0.95, 0.6 * w, 0.0];
        blow.turn[s] = [-1.5, -0.3 * w, 0.0];
        blow.turn[f] = [0.55, -0.3 * w, 0.5 * w];
    }
    // the blow pressed a little deeper (the held frame), then back
    let mut press = blow;
    press.shift[2] -= 0.5;
    press.turn[TORSO][0] -= 0.08;
    match k % 10 {
        0 => rest,
        1 => blend(&rest, &coil, 0.7),
        2 => coil,
        3 => blend(&coil, &top, 0.35),
        4 => top,
        5 => blow,
        6 => press,
        7 => blow,
        8 => blend(&blow, &rest, 0.55),
        _ => blend(&blow, &rest, 0.9),
    }
}

/// Both hands on the haft: the arms brought together in front at `reach` (pitch of the upper arms: 0 down, 1.5
/// level ahead, 3 overhead), the hammer leaning on from there by `lean` (0: along the forearms).
fn two_hands(p: &mut Pose, reach: f32, lean: f32) {
    p.turn[UPPER_R] = [reach, -0.5, 0.0];
    p.turn[UPPER_L] = [reach, 0.55, 0.0];
    p.turn[LOWER_R] = [0.3, 0.0, 0.5];
    p.turn[LOWER_L] = [0.35, 0.0, -0.6];
    p.tool_on = LOWER_R;
    p.turn[TOOL] = [lean, 0.0, 0.0];
}

/// The guard both two-handed swings start from and come back to: the ready stance's legs, the hammer held across
/// in front in both hands, head up.
fn guard() -> Pose {
    let mut p = ready(0);
    p.turn[PELVIS] = [0.0, 0.0, 0.15];
    p.turn[TORSO] = [-0.1, 0.0, 0.2];
    p.turn[HEAD] = [0.08, 0.0, -0.3];
    two_hands(&mut p, 0.9, 1.5);
    p
}

/// The overhead smash, two-handed, frame `k` of 10: from the guard she rears back with the hammer high behind her
/// head, up on her toes, then folds and brings it straight down in front, holds the blow, and rises.
pub fn smash(k: usize) -> Pose {
    let rest = guard();
    let mut high = rest;
    high.shift = [0.0, -0.4, 1.0];
    high.turn[PELVIS] = [0.0, 0.0, 0.0];
    high.turn[TORSO] = [0.3, 0.0, 0.0];
    high.turn[HEAD] = [-0.1, 0.0, 0.0];
    two_hands(&mut high, 2.9, 0.75);
    for (t, s, f) in [(THIGH_R, SHIN_R, FOOT_R), (THIGH_L, SHIN_L, FOOT_L)] {
        high.turn[t][0] = 0.05;
        high.turn[s][0] = -0.1;
        high.turn[f][0] = -0.4;
    }
    let mut blow = rest;
    blow.shift = [0.0, 0.9, -2.6];
    blow.turn[PELVIS] = [0.0, 0.0, 0.0];
    blow.turn[TORSO] = [-0.65, 0.0, 0.0];
    blow.turn[HEAD] = [0.4, 0.0, 0.0];
    two_hands(&mut blow, 1.15, -0.45);
    for (t, s, f, w) in [(THIGH_R, SHIN_R, FOOT_R, 1.0f32), (THIGH_L, SHIN_L, FOOT_L, -1.0)] {
        blow.turn[t] = [1.0, 0.6 * w, 0.0];
        blow.turn[s] = [-1.6, -0.3 * w, 0.0];
        blow.turn[f] = [0.6, -0.3 * w, 0.5 * w];
    }
    let mut press = blow;
    press.shift[2] -= 0.5;
    press.turn[TORSO][0] -= 0.08;
    match k % 10 {
        0 => rest,
        1 => blend(&rest, &high, 0.5),
        2 => blend(&rest, &high, 0.9),
        3 => high,
        4 => high,
        5 => blow,
        6 => press,
        7 => blow,
        8 => blend(&blow, &rest, 0.55),
        _ => blend(&blow, &rest, 0.9),
    }
}

/// The level sweep, two-handed, frame `k` of 10: she winds round to her right with the hammer level, weight on
/// the back foot, whips it flat across in front in one frame, follows through far round to the left, and unwinds.
pub fn sweep(k: usize) -> Pose {
    let rest = guard();
    let level = |twist: f32, hips: f32, lean: f32, sink: f32| {
        let mut p = rest;
        p.shift = [-0.8 * twist, 0.0, sink];
        p.turn[PELVIS] = [0.0, 0.0, hips];
        p.turn[TORSO] = [lean, 0.0, twist];
        p.turn[HEAD] = [0.05, 0.0, -(twist + hips) * 0.75];
        two_hands(&mut p, 1.45, 0.15);
        p
    };
    let wind = level(1.15, 0.45, 0.05, -1.2);
    let across = level(-0.2, -0.1, -0.2, -1.6);
    let through = level(-1.25, -0.5, -0.12, -1.3);
    let far = level(-1.4, -0.55, -0.1, -1.1);
    match k % 10 {
        0 => rest,
        1 => blend(&rest, &wind, 0.6),
        2 => wind,
        3 => wind,
        4 => across,
        5 => through,
        6 => far,
        7 => through,
        8 => blend(&through, &rest, 0.55),
        _ => blend(&through, &rest, 0.9),
    }
}

/// Each guild candidate's own way of standing, frame `k` of 8 (Heph 2026-12-18: animation is one of the three
/// things that tell characters apart; the Red Mage "just try to make me move", the Sage "taking this all in", the
/// Monk a ballerina).
/// How many frames each character's idle runs, at STANCE_FPS (Heph 2026-12-18: "Dont be afraid to give them all
/// longer, slower idles"; the Sage's look-around at a third of its first speed).
pub const STANCE_FPS: u32 = 8;
pub fn stance_frames(who: &str) -> usize {
    match who {
        "sage" => 28,
        "white-mage" | "monk" | "green-mage" => 24,
        "red-mage" => 20,
        "bard" | "black-mage" => 20,
        _ => 16,
    }
}
/// The [pitch, spread] that points an upper arm along `to` in the world (x her right, y her front, z up; any
/// length) whatever her hips, waist and chest are doing in `pose`: a hanging arm obeys gravity, not the ribs.
fn hang(pose: &Pose, to: V3) -> [f32; 2] {
    let chest = mmul(&rot(pose.turn[PELVIS]), &mmul(&rot(pose.turn[TORSO]), &rot(pose.turn[CHEST])));
    let n = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt().max(1e-6);
    let want = [to[0] / n, to[1] / n, to[2] / n];
    let (mut best, mut span) = ([0.0f32, 0.0f32], 1.5f32);
    for _ in 0..4 {
        let (mid, mut near) = (best, f32::MAX);
        for i in -10..=10 {
            for j in -10..=10 {
                let t = [mid[0] + i as f32 * span * 0.1, mid[1] + j as f32 * span * 0.1];
                let m = mmul(&chest, &mmul(&rot([t[0], 0.0, 0.0]), &rot([0.0, -t[1], 0.0])));
                let d = mv(&m, [0.0, 0.0, -1.0]);
                let e = (d[0] - want[0]).powi(2) + (d[1] - want[1]).powi(2) + (d[2] - want[2]).powi(2);
                if e < near {
                    (near, best) = (e, t);
                }
            }
        }
        span *= 0.12;
    }
    best
}

/// The Monk's idle with her arms up in the kung fu guard and crane (v70/v71) instead of by her side.
const MONK_IDLE_GUARD: bool = false;

pub fn stance(who: &str, k: usize) -> Pose {
    let n = stance_frames(who);
    let u = (k % n) as f32 / n as f32;
    let a = u * std::f32::consts::TAU;
    let (b, late, later) = (a.sin(), (a - 0.9).sin(), (a - 1.8).sin());
    let mut p = Pose::default();
    // At 48 px a move under about two pixels does not register (Heph 2026-12-18: "every movement needs
    // exaggeration"; think of Capcom's fighters). So every idle is one big pump: the knees flex and the whole body
    // sinks and rises on them (`grounded` keeps the feet down), the chest follows a beat late, the arms and head
    // later still. `amp` is how much of it a character shows; `wide` how far apart the feet are planted.
    let (wide, base, amp): (f32, f32, f32) = match who {
        "red-mage" => (0.9, 0.66, 0.45),
        "sage" => (0.14, 0.06, 0.3),
        "white-mage" => (0.12, 0.05, 0.35),
        "black-mage" => (0.3, 0.2, 0.8),
        "thief" => (0.62, 0.62, 1.1),
        "green-mage" => (0.5, 0.26, 0.9),
        "bard" => (0.42, 0.2, 0.35),
        "monk" => (0.0, 0.0, 1.0),
        _ => (0.6, 0.4, 1.0),
    };
    // the planted ones (up and down, both sides alike: "come at me") drop fast and heavy and rise slowly, as
    // Slynyrd times a fighting idle; the rest breathe evenly
    let ease = |x: f32| x * x * (3.0 - 2.0 * x);
    let pump = match who {
        "sage" | "white-mage" | "monk" | "green-mage" | "bard" | "black-mage" => 0.5 - 0.5 * b,
        _ => if u < 0.22 { ease(u / 0.22) } else { 1.0 - ease((u - 0.22) / 0.78) },
    };
    let bend = base + 0.3 * amp * pump;
    p.turn[THIGH_R] = [bend, wide, 0.0];
    p.turn[THIGH_L] = [bend, -wide, 0.0];
    p.turn[SHIN_R] = [-2.0 * bend, -wide * 0.45, 0.0];
    p.turn[SHIN_L] = [-2.0 * bend, wide * 0.45, 0.0];
    p.turn[FOOT_R] = [bend, -wide * 0.55, 0.3 + wide * 0.5];
    p.turn[FOOT_L] = [bend, wide * 0.55, -0.3 - wide * 0.5];
    // the chest tips forward as the body sinks, the head staying level a beat behind
    p.turn[TORSO] = [-0.14 * amp * (0.5 - 0.5 * late), 0.0, 0.0];
    p.turn[HEAD] = [0.1 * amp * (0.5 - 0.5 * later), 0.0, 0.0];
    // the bend runs up the spine like a wave: waist, then chest, then head (never exactly nothing, so the
    // chest is always this pose's own)
    p.turn[CHEST] = [0.13 * amp * (0.5 - 0.5 * later) - 0.05 * amp - 0.001, 0.0, 0.0];
    // loose shoulders: elbows well off the ribs, the arms pumping late
    let swing = amp * (0.5 - 0.5 * later);
    p.turn[UPPER_R] = [0.1, 0.38 + 0.16 * swing, 0.0];
    p.turn[UPPER_L] = [0.1, -0.38 - 0.16 * swing, 0.0];
    p.turn[LOWER_R] = [0.45 + 0.3 * swing, 0.0, 0.0];
    p.turn[LOWER_L] = [0.45 + 0.3 * swing, 0.0, 0.0];
    let plus = |p: &mut Pose, bone: usize, t: [f32; 3]| {
        for j in 0..3 {
            p.turn[bone][j] += t[j];
        }
    };
    match who {
        // planted: feet very wide and flat, knees deep, turned so the shield leads, the board upright like a wall,
        // chin down; she sinks slowly and heavily and nothing else moves
        "red-mage" => {
            // defensive without hiding (Heph): the great board stood out at her left front, a shoulder behind
            // it, her head and her sword side clear of it; she looks over its rim
            // squat and broad (Heph: "too tall/skinny"): feet far apart, knees deep, both elbows well out
            p.turn[PELVIS] = [0.0, 0.0, -0.15];
            plus(&mut p, HEAD, [-0.1, 0.0, 0.15]);
            plus(&mut p, TORSO, [-0.12, 0.0, 0.0]);
            // shoulders rolled forward over the board, a bull's hunch; she breathes with her whole back
            plus(&mut p, CHEST, [-0.14, 0.0, -0.12]);
            // the board hangs from a straight left arm, carried a little forward so it clears her knee; the
            // forearm undoes what the shoulder does, so the board stays upright
            p.turn[UPPER_L] = [0.42, -0.2, 0.0];
            p.turn[LOWER_L] = [-0.42 - p.turn[TORSO][0] - p.turn[CHEST][0], 0.2, 0.0];
            p.turn[UPPER_R] = [-0.3, 0.95, 0.0];
            p.turn[LOWER_R] = [0.7, -0.2, 0.0];
        }
        // watchful: upright and still, a hand at his chin; the head sweeps wide from side to side, tilting
        "sage" => {
            plus(&mut p, HEAD, [0.04 + 0.08 * (2.0 * a).cos(), 0.14 * b, 0.8 * b]);
            // (the look runs down him: eyes, head, then the shoulders come round after, then the waist)
            plus(&mut p, TORSO, [0.04, 0.0, 0.12 * later]);
            plus(&mut p, CHEST, [0.06, 0.0, 0.38 * late]);
            p.shift = [0.5 * later, 0.0, 0.0];
            p.turn[UPPER_R] = [0.35, -0.3, 0.0];
            p.turn[LOWER_R] = [1.35, 0.0, 0.6];
            p.turn[TOOL] = [-0.4, 0.0, 0.0];
            p.turn[UPPER_L] = [0.6, 0.5, 0.0];
            p.turn[LOWER_L] = [2.2, 0.0, -0.3];
        }
        // a ballerina: up on one toe, the other foot drawn up to the knee (retire), arms rounded before her and
        // opening wide as she rises; the big head and the braids hide anything at her sides
        "monk" => {
            // martial arts and ballet at once, and loose (Heph 2026-12-18: "loosen up her stance, and make it
            // obvious that it is martial arts + ballet. You need to really sell every motion"). A second-position
            // plie IS a horse stance: she sinks into it wide and turned out, one palm out in guard and one fist
            // drawn back at the hip, then floats up through it onto her toes, feet drawing together, both arms
            // sweeping out and up to a rounded fifth over her head, and melts down again; the hips and
            // shoulders roll with it and nothing ever locks
            let up = 0.5 - 0.5 * a.cos();
            let _arm = 0.5 - 0.5 * (a - 0.7).cos();
            let bend = 0.2 + 0.25 * (1.0 - up);
            let wide = 0.3 - 0.1 * up;
            p.turn[THIGH_R] = [bend, wide, 0.0];
            p.turn[THIGH_L] = [bend, -wide, 0.0];
            p.turn[SHIN_R] = [-2.0 * bend, -wide * 0.45, 0.0];
            p.turn[SHIN_L] = [-2.0 * bend, wide * 0.45, 0.0];
            p.turn[FOOT_R] = [bend - 0.5 * up, -wide * 0.55, 0.3 + wide * 0.6];
            p.turn[FOOT_L] = [bend - 0.5 * up, wide * 0.55, -0.3 - wide * 0.6];
            // One wave runs up her (Heph 2026-12-18 on v70: "Still needs more spine-to-arm flow cohesion"): the
            // hand change is not the arms' own doing. It starts in the hips as she pushes up out of the plie,
            // and each joint above takes it a beat later: waist, chest, shoulder, elbow, hand, like a whip.
            // `w(lag)` is that one change, 0 = guard, 1 = crane, seen `lag` later.
            let e = |u: f32| u * u * (3.0 - 2.0 * u);
            let w = |lag: f32| e(0.5 - 0.5 * (a - lag).cos());
            let chest = w(0.65);
            // (guard: her left side leads, the right fist drawn back with its shoulder; crane: the right side
            // comes through and lifts, the ribs opening under the rising arm)
            // (Heph 2026-12-20 on the rebuilt folk: "her stance is still super drunk". With a head a third of her
            // height, the hips sliding side to side, the pelvis rolling and the shoulders counter-turning read as
            // reeling. She now stays square and centred: the wave only runs up and down her, no sway or roll.)
            p.shift = [0.0; 3];
            p.turn[PELVIS] = [0.0, 0.0, 0.0];
            p.turn[TORSO] = [-0.04, 0.0, 0.0];
            p.turn[CHEST] = [0.08 * chest - 0.02, 0.0, 0.0];
            // (her eyes stay on you: the head undoes most of the turn, and tips with the chest)
            p.turn[HEAD] = [0.03 + 0.08 * w(0.8), 0.0, 0.0];
            // The arms are kung fu, the legs are ballet ("Monk's arms feel weirdly nonmartial" of the old port
            // de bras). Guard: left palm out before her chin on a bent elbow, right fist chambered at her
            // ribs. Crane ("white crane spreads its wings"): the right rises past her side to a bent block
            // above her brow, the left palm presses down by her hip. The shoulder takes the wave from the
            // chest, the elbow leads the hand through the change and the hand arrives last.
            let (sh, el) = (e(w(0.95)), e(w(1.3)));
            let drag = (sh - el).max(0.0);
            let out = (sh * std::f32::consts::PI).sin();
            if MONK_IDLE_GUARD {
                p.turn[UPPER_L] = [1.15 - 0.8 * sh, -0.4 - 0.2 * sh - 0.2 * out, 0.0];
                p.turn[LOWER_L] = [0.75 - 0.3 * el + 1.2 * drag, 0.0, -0.2];
                p.turn[UPPER_R] = [-0.85 + 3.0 * sh, 0.2 + 0.1 * sh + 0.55 * out, 0.0];
                p.turn[LOWER_R] = [1.95 - 1.0 * el + 0.9 * drag, 0.0, 0.5 * el];
            } else {
                // Arms by her side (Heph 2026-12-18: "the monk's arms being up just isnt serving us... May reverse
                // later"): they hang a little out from the hips on soft elbows, and still take the end of the wave,
                // one drifting forward as the other drifts back, the forearms trailing.
                let swing = 0.14 * (sh - 0.5);
                // (they hang from gravity, not from the chest: whatever the spine does, each upper arm is aimed at
                // the ground in the world, drifting forward and back with the wave; the aim is a little inward
                // because her elbows sit wider than her shoulders at rest, which leaves the arms just off the hips)
                let l = hang(&p, [0.12 - 0.04 * out, 0.04 + swing, -1.0]);
                let r = hang(&p, [-0.12 + 0.04 * out, 0.04 - swing, -1.0]);
                p.turn[UPPER_L] = [l[0], l[1], 0.0];
                p.turn[LOWER_L] = [0.28 + 0.3 * drag, 0.0, 0.0];
                p.turn[UPPER_R] = [r[0], r[1], 0.0];
                p.turn[LOWER_R] = [0.28 + 0.3 * drag, 0.0, 0.0];
            }
        }
        // low and coiled, on the balls of her feet, the dagger back in a reverse grip, head flicking to the side
        "thief" => {
            p.turn[FOOT_R][0] -= 0.35;
            p.turn[FOOT_L][0] -= 0.35;
            // a cat's weave: the weight pours from one bent leg to the other, the hips leading, the ribs
            // sliding the other way over them, the head last
            p.shift = [1.7 * b, -0.6, 0.0];
            p.turn[PELVIS] = [0.0, 0.16 * b, 0.4 + 0.15 * b];
            plus(&mut p, TORSO, [-0.22, -0.12 * b, 0.2]);
            plus(&mut p, CHEST, [-0.22, -0.14 * late, 0.25 - 0.3 * late]);
            plus(&mut p, HEAD, [0.3, 0.0, -0.75 + if u >= 0.62 && u < 0.9 { 1.1 } else { 0.0 }]);
            p.turn[UPPER_R] = [-0.75, 0.6, 0.0];
            p.turn[LOWER_R] = [1.1, 0.0, 0.0];
            p.turn[TOOL] = [2.4, 0.0, 0.0];
            // the free hand feels the air out in front, low and wide
            p.turn[UPPER_L] = [0.9 + 0.3 * later, -0.6 - 0.3 * late, 0.0];
            p.turn[LOWER_L] = [0.7 + 0.3 * swing, 0.0, 0.0];
        }
        // gentle: feet together, the crook upright before her in both hands, head tilting, a slow wide sway
        "white-mage" => {
            p.shift = [1.0 * b, 0.0, 0.0];
            plus(&mut p, TORSO, [0.0, -0.09 * b, 0.0]);
            // a reed in a breeze: the sway climbs her, chest after waist, head after chest
            plus(&mut p, CHEST, [0.06, -0.1 * late, 0.08 * late]);
            plus(&mut p, HEAD, [-0.04, 0.2 + 0.1 * late, 0.0]);
            p.turn[UPPER_R] = [0.5, -0.35, 0.0];
            p.turn[LOWER_R] = [0.9, 0.0, 0.4];
            p.turn[TOOL] = [-1.4, 0.0, -0.4];
            p.turn[UPPER_L] = [0.55, 0.5, 0.0];
            p.turn[LOWER_L] = [1.0, 0.0, -0.6];
        }
        // studious: a finger pushing his glasses up, the wand out wide and drawing big circles
        "black-mage" => {
            // he rocks back on his heels as the wand comes round the top of its circle and leans in after it
            // as it comes down, the whole spine following the wand hand
            p.shift = [0.5 * b, -0.7 * a.cos(), 0.0];
            plus(&mut p, TORSO, [0.08 + 0.08 * a.cos(), 0.0, -0.15]);
            plus(&mut p, CHEST, [0.1 + 0.14 * a.cos(), -0.08 * b, -0.1 + 0.3 * b]);
            plus(&mut p, HEAD, [0.06, -0.06, 0.15 - 0.15 * late]);
            p.turn[UPPER_L] = [0.7, 0.45, 0.0];
            p.turn[LOWER_L] = [2.25 + if u < 0.2 { 0.2 } else { 0.0 }, 0.0, -0.35];
            p.turn[UPPER_R] = [0.9 + 0.55 * a.cos(), 0.75 + 0.4 * b, 0.0];
            p.turn[LOWER_R] = [1.0, 0.0, 0.0];
            p.turn[TOOL] = [0.45 * a.cos(), 0.45 * b, 0.0];
        }
        // easy and springy, the bow grounded at her side, the other arm out wide as a perch, face lifted to her
        // eagle and following it round
        "green-mage" => {
            p.shift = [0.6 * b, 0.0, 0.0];
            p.turn[PELVIS] = [0.0, 0.12 * b, 0.0];
            plus(&mut p, TORSO, [0.06, -0.14 * b, 0.1]);
            // she turns from the waist to follow the bird, open-chested, bouncing on her toes
            plus(&mut p, CHEST, [0.14, -0.1 * late, 0.4 * late]);
            p.turn[FOOT_R][0] -= 0.3 * (0.5 - 0.5 * b);
            p.turn[FOOT_L][0] -= 0.3 * (0.5 - 0.5 * b);
            plus(&mut p, HEAD, [0.25, 0.0, 0.35 * b]);
            p.turn[UPPER_L] = [0.3, -1.25 - 0.15 * late, 0.0];
            p.turn[LOWER_L] = [1.0 + 0.15 * later, 0.0, 0.0];
        }
        // jaunty: shifting from foot to foot to his own tune (Heph 2026-12-18), the flute at his lips, head and
        // shoulders rocking
        "bard" => {
            let beat = (2.0 * a).sin();
            // the weight rocks right over one foot, then the other; the free foot comes right off the ground
            let (on_r, on_l) = (b.max(0.0), (-b).max(0.0));
            // (Heph: the first try was "good directionally but too much": an easy sway, the heel just lifting)
            p.shift = [1.2 * b, 0.0, 0.0];
            plus(&mut p, THIGH_L, [0.22 * on_r, 0.0, 0.0]);
            plus(&mut p, SHIN_L, [-0.44 * on_r, 0.0, 0.0]);
            plus(&mut p, FOOT_L, [-0.35 * on_r, 0.0, 0.0]);
            plus(&mut p, THIGH_R, [0.22 * on_l, 0.0, 0.0]);
            plus(&mut p, SHIN_R, [-0.44 * on_l, 0.0, 0.0]);
            plus(&mut p, FOOT_R, [-0.35 * on_l, 0.0, 0.0]);
            p.turn[PELVIS] = [0.0, 0.08 * b, 0.0];
            plus(&mut p, TORSO, [0.1, -0.1 * b, -0.2]);
            // (the ribs tip against the hips: an easy S through him, still no more than a sway)
            plus(&mut p, CHEST, [0.06, -0.12 * late, -0.1 + 0.08 * beat]);
            plus(&mut p, HEAD, [0.05, 0.08 * beat, 0.25]);
            p.turn[UPPER_R] = [0.9, -0.55, 0.0];
            p.turn[LOWER_R] = [1.5, 0.0, 0.5];
            p.turn[TOOL] = [-0.9, 1.3, 0.0];
            p.turn[UPPER_L] = [0.9, 0.6, 0.0];
            p.turn[LOWER_L] = [1.4, 0.0, -0.5];
        }
        // sword forward, shield up, bouncing ready
        "fighter" => {
            // a duellist on his toes: side on, rocking from the back foot to the front; as he sinks the shield
            // punches out and the sword draws back over his shoulder, as he rises the point comes forward and
            // the shield folds to his chest. The shoulders turn against the hips all the while.
            p.shift = [0.0, 1.1 * b, 0.0];
            p.turn[PELVIS] = [0.0, 0.0, 0.4];
            p.turn[FOOT_R][0] -= 0.25;
            p.turn[FOOT_L][0] -= 0.25;
            plus(&mut p, TORSO, [-0.08, 0.0, -0.1]);
            plus(&mut p, CHEST, [-0.1, 0.06 * b, -0.2 + 0.3 * late]);
            plus(&mut p, HEAD, [0.05, 0.0, -0.3]);
            p.turn[UPPER_L] = [0.8 + 0.35 * late, -0.3, 0.0];
            p.turn[LOWER_L] = [0.7 - 0.3 * late, 0.0, -0.4];
            p.turn[UPPER_R] = [0.3 - 0.6 * late, 0.6, 0.0];
            p.turn[LOWER_R] = [1.0 + 0.3 * late, 0.0, 0.0];
            p.turn[TOOL] = [1.9 + 0.35 * later, 0.0, 0.0];
        }
        // sass (Heph 2026-12-18: "a hammer-swinging smith with sass and a swing in her hip"): the weight rolls
        // from hip to hip, the ribs tipping the other way over it, a fist planted on the high hip, the hammer
        // riding her shoulder and hopping on it a beat behind, chin up
        "smith2" | "smith" => {
            p.shift = [1.7 * b, 0.0, 0.0];
            p.turn[PELVIS] = [0.0, 0.22 * b, 0.2];
            plus(&mut p, TORSO, [-0.04, -0.16 * b, 0.15]);
            plus(&mut p, CHEST, [0.1, -0.2 * late, 0.1 - 0.22 * late]);
            plus(&mut p, HEAD, [0.1, 0.12 * later, -0.3]);
            p.turn[UPPER_L] = [-0.1, -0.85, 0.0];
            p.turn[LOWER_L] = [0.35, 1.45, 0.0];
            p.turn[UPPER_R] = [-0.35 + 0.12 * late, 0.45, 0.0];
            p.turn[LOWER_R] = [2.1 + 0.14 * late, 0.0, 0.0];
            p.turn[TOOL] = [2.3 + 0.18 * later, 0.0, 0.0];
        }
        _ => p = ready((u * 6.0) as usize),
    }
    p
}

/// The Monk's kata (Heph 2026-12-18: "House of Flying Daggers meets the Matrix"; her braids and sashes are spring
/// chains, so the moves are chosen to throw them about): frame `k` of KATA_FRAMES at KATA_FPS. On one toe; a coil;
/// a floating double-spin side kick (the game turns and lifts her: `kata_motion`); a low landing into a palm
/// strike; a long slow bend over backwards with the arms wheeling; a snap high kick; and back to her toe.
pub const KATA_FRAMES: usize = 96;
pub const KATA_FPS: f32 = 20.0;
/// Frame `k` of the Monk's kata: from motion capture (mocap/monk-kata.txt, Heph 2026-12-20: "find you real
/// animations"), or the hand-keyed one below with MONK_KATA=keyed.
pub fn monk_kata(k: usize) -> Pose {
    static CLIP: std::sync::OnceLock<Clip> = std::sync::OnceLock::new();
    if keyed_kata() {
        return monk_kata_keyed(k);
    }
    CLIP.get_or_init(|| Clip::parse(include_str!("mocap/monk-kata.txt"), KATA_FPS)).pose(k % KATA_FRAMES)
}
fn keyed_kata() -> bool {
    std::env::var("MONK_KATA").map_or(false, |v| v == "keyed")
}
/// The hand-keyed kata (authored at 10 frames a second, played on the 20 fps clock).
pub fn monk_kata_keyed(k: usize) -> Pose {
    let f = (k % KATA_FRAMES) as f32 * 0.5;
    let mut rest = stance("monk", 0);
    rest.tail = false;
    let set = |list: &[(usize, [f32; 3])]| {
        let mut p = Pose { tail: false, ..Pose::default() };
        for (bone, t) in list {
            p.turn[*bone] = *t;
        }
        p
    };
    // Every move is sold (Heph 2026-12-18: "really sell every motion"; "martial arts + ballet"): each has a
    // wind-up, one long clean line held, and a follow-through. Re-authored for the rebuilt folk (Heph 2026-12-20:
    // "Monk is just a mess of random bending overs"): the head is a third of her now, so any tip of the spine
    // swings it about and shows the crown; the spine stays near upright and the limbs tell the move, and every
    // line reads side on, which is how the game shows her.
    // the salute: up onto her toes, feet together, both fists drawn back to the ribs
    let prep = set(&[
        (THIGH_R, [0.0, 0.08, 0.0]), (THIGH_L, [0.0, -0.08, 0.0]), (FOOT_R, [-0.95, 0.0, 0.3]), (FOOT_L, [-0.95, 0.0, -0.3]),
        (TORSO, [0.04, 0.0, 0.0]), (CHEST, [0.1, 0.0, 0.0]), (HEAD, [0.0, 0.0, 0.0]),
        (UPPER_R, [-0.65, 0.3, 0.0]), (LOWER_R, [1.75, 0.0, 0.0]), (UPPER_L, [-0.65, -0.3, 0.0]), (LOWER_L, [1.75, 0.0, 0.0]),
    ]);
    // the crouch she springs from: knees deep, back still tall, both fists cocked low at the hips
    let coil = Pose {
        shift: [0.0, -0.4, 0.0],
        ..set(&[
            (THIGH_R, [1.3, 0.35, 0.0]), (THIGH_L, [1.3, -0.35, 0.0]), (SHIN_R, [-2.4, 0.0, 0.0]), (SHIN_L, [-2.4, 0.0, 0.0]),
            (FOOT_R, [0.85, 0.0, 0.3]), (FOOT_L, [0.85, 0.0, -0.3]), (PELVIS, [0.0, 0.0, 0.2]), (TORSO, [-0.22, 0.0, 0.1]), (CHEST, [0.05, 0.0, 0.1]), (HEAD, [0.12, 0.0, -0.3]),
            (UPPER_R, [-0.55, 0.3, 0.0]), (LOWER_R, [1.6, 0.0, 0.0]), (UPPER_L, [-0.55, -0.3, 0.0]), (LOWER_L, [1.6, 0.0, 0.0]),
        ])
    };
    // in the air, spinning: balled up tight, knees to her chest, forearms crossed over them
    let tuck = set(&[
        (THIGH_R, [1.85, 0.15, 0.0]), (THIGH_L, [1.85, -0.15, 0.0]), (SHIN_R, [-2.5, 0.0, 0.0]), (SHIN_L, [-2.5, 0.0, 0.0]),
        (FOOT_R, [-0.6, 0.0, 0.0]), (FOOT_L, [-0.6, 0.0, 0.0]), (TORSO, [-0.12, 0.0, 0.0]), (CHEST, [-0.05, 0.0, 0.0]), (HEAD, [0.1, 0.0, 0.0]),
        (UPPER_R, [1.0, -0.35, 0.0]), (LOWER_R, [1.6, 0.0, 0.9]), (UPPER_L, [1.0, 0.35, 0.0]), (LOWER_L, [1.6, 0.0, -0.9]),
    ]);
    // ...and out of the spin into a flying kick: the right leg shot out straight ahead, the left folded under her,
    // a fist guarding her chin and the other arm flung back
    let fly = set(&[
        (THIGH_R, [1.5, 0.08, 0.0]), (SHIN_R, [-0.05, 0.0, 0.0]), (FOOT_R, [-0.45, 0.0, 0.0]),
        (THIGH_L, [0.25, -0.1, 0.0]), (SHIN_L, [-2.3, 0.0, 0.0]), (FOOT_L, [-0.7, 0.0, 0.0]),
        (TORSO, [0.12, 0.0, 0.0]), (CHEST, [0.05, 0.0, 0.0]), (HEAD, [0.0, 0.0, 0.0]),
        (UPPER_L, [1.0, -0.2, 0.0]), (LOWER_L, [1.8, 0.0, 0.0]), (UPPER_R, [-0.6, 0.45, 0.0]), (LOWER_R, [0.3, 0.0, 0.0]),
    ]);
    // landing into the punch: a long front stance, left knee over the toe and the back leg straight, the hips
    // turned into a straight right punch at shoulder height while the left fist snaps back to the ribs; `hit`
    // drives it past its mark for a frame
    let punch = |hit: f32| Pose {
        shift: [0.0, 1.8 + 0.8 * hit, 0.0],
        ..set(&[
            (THIGH_L, [0.9, -0.2, 0.0]), (SHIN_L, [-1.0, 0.05, 0.0]), (FOOT_L, [0.1, 0.0, -0.2]),
            (THIGH_R, [-0.6, 0.2, 0.0]), (SHIN_R, [-0.1, 0.0, 0.0]), (FOOT_R, [0.6, 0.0, 0.5]),
            (PELVIS, [0.0, 0.0, 0.35]), (TORSO, [-0.1 - 0.05 * hit, 0.0, 0.15]), (CHEST, [0.0, 0.0, 0.25]), (HEAD, [0.08, 0.0, -0.6]),
            (UPPER_R, [1.55, 0.05, 0.0]), (LOWER_R, [0.1 * (1.0 - hit), 0.0, 0.0]), (UPPER_L, [-0.6, -0.3, 0.0]), (LOWER_L, [1.8, 0.0, 0.0]),
        ])
    };
    // a breath in a wide horse stance, fists at her hips
    let horse = set(&[
        (THIGH_R, [0.85, 0.55, 0.0]), (THIGH_L, [0.85, -0.55, 0.0]), (SHIN_R, [-1.35, 0.0, 0.0]), (SHIN_L, [-1.35, 0.0, 0.0]),
        (FOOT_R, [0.5, 0.0, 0.4]), (FOOT_L, [0.5, 0.0, -0.4]), (TORSO, [-0.05, 0.0, 0.0]), (CHEST, [0.05, 0.0, 0.0]), (HEAD, [0.0, 0.0, 0.0]),
        (UPPER_R, [-0.5, 0.35, 0.0]), (LOWER_R, [1.7, 0.0, 0.0]), (UPPER_L, [-0.5, -0.35, 0.0]), (LOWER_L, [1.7, 0.0, 0.0]),
    ]);
    // the crane: up on the left leg, the right knee drawn high, one arm reaching on ahead and the other swept back
    // behind, both rising (`w`) like wings (kept fore and aft: side on, arms out to the sides vanish behind her)
    let crane = |w: f32| {
        set(&[
            (THIGH_L, [0.05, -0.05, 0.0]), (FOOT_L, [-0.25, 0.0, -0.2]), (THIGH_R, [1.75, 0.15, 0.0]), (SHIN_R, [-2.1, 0.0, 0.0]), (FOOT_R, [-0.9, 0.0, 0.0]),
            (TORSO, [0.04, 0.0, 0.0]), (CHEST, [0.08 + 0.06 * w, 0.0, 0.0]), (HEAD, [0.0, 0.0, 0.0]),
            (UPPER_L, [0.8 + 1.1 * w, -0.25, 0.0]), (LOWER_L, [0.5 - 0.3 * w, 0.0, 0.0]), (UPPER_R, [-0.5 - 0.7 * w, 0.4, 0.0]), (LOWER_R, [0.3, 0.0, 0.0]),
        ])
    };
    // the kick: the knee snatched up tight under a boxer's guard (the chamber), then the leg snapped straight out
    // level ahead of her, on her standing toe (a leg thrown up past the head hides behind it at this size)
    let chamber = set(&[
        (THIGH_L, [0.0, 0.1, 0.0]), (FOOT_L, [-0.9, 0.0, 0.0]), (THIGH_R, [1.75, 0.15, 0.0]), (SHIN_R, [-2.3, 0.0, 0.0]), (FOOT_R, [-0.7, 0.0, 0.0]),
        (PELVIS, [0.0, 0.0, 0.2]), (TORSO, [-0.05, 0.0, 0.15]), (CHEST, [-0.04, 0.0, 0.2]), (HEAD, [0.08, 0.0, -0.4]),
        (UPPER_L, [1.1, -0.25, 0.0]), (LOWER_L, [1.5, 0.0, 0.0]), (UPPER_R, [0.75, 0.3, 0.0]), (LOWER_R, [1.75, 0.0, 0.0]),
    ]);
    let high = set(&[
        (THIGH_L, [0.0, 0.1, 0.0]), (FOOT_L, [-0.95, 0.0, 0.0]), (THIGH_R, [1.85, 0.1, 0.0]), (SHIN_R, [-0.05, 0.0, 0.0]), (FOOT_R, [-0.6, 0.0, 0.0]),
        (TORSO, [0.18, 0.0, 0.0]), (CHEST, [0.1, 0.0, 0.0]), (HEAD, [-0.05, 0.0, 0.0]),
        (UPPER_L, [0.9, -0.2, 0.0]), (LOWER_L, [1.75, 0.0, 0.0]), (UPPER_R, [-0.55, 0.55, 0.0]), (LOWER_R, [0.25, 0.0, 0.0]),
    ]);
    // and down into her guard: left foot forward, knees soft, back heel up, both fists up before her
    let guard = set(&[
        (THIGH_L, [0.5, -0.15, 0.0]), (SHIN_L, [-0.7, 0.0, 0.0]), (FOOT_L, [0.2, 0.0, -0.2]),
        (THIGH_R, [-0.3, 0.15, 0.0]), (SHIN_R, [-0.55, 0.0, 0.0]), (FOOT_R, [0.5, 0.0, 0.4]),
        (PELVIS, [0.0, 0.0, 0.3]), (TORSO, [-0.05, 0.0, 0.1]), (CHEST, [0.0, 0.0, 0.1]), (HEAD, [0.05, 0.0, -0.45]),
        (UPPER_L, [1.1, -0.2, 0.0]), (LOWER_L, [1.4, 0.0, 0.0]), (UPPER_R, [0.7, 0.25, 0.0]), (LOWER_R, [1.9, 0.0, 0.0]),
    ]);
    // (frame, pose): held between equal neighbours, eased between different ones; strikes arrive fast. The game's
    // buttons cut it at 2.25 s (Leap), 3.3 s (Fist) and 4.8 s (Death).
    let keys: [(f32, Pose); 20] = [
        (0.0, rest), (3.0, rest), (6.0, prep), (7.0, prep), (9.0, coil), (10.0, coil), (12.0, tuck), (16.0, tuck), (18.5, fly), (21.0, fly),
        (23.0, punch(1.0)), (24.5, punch(0.0)), (27.0, punch(0.0)),
        (30.0, horse), (33.0, crane(0.0)), (39.0, crane(1.0)), (40.0, chamber), (41.0, high), (44.0, high), (46.5, guard),
    ];
    let keys: Vec<(f32, Pose)> = keys.into_iter().chain([(48.0, rest)]).collect();
    let at = |f: f32| {
        let f = f.rem_euclid(48.0);
        let n = keys.iter().rposition(|key| key.0 <= f).unwrap_or(0).min(keys.len() - 2);
        let u = ((f - keys[n].0) / (keys[n + 1].0 - keys[n].0)).clamp(0.0, 1.0);
        blend(&keys[n].1, &keys[n + 1].1, u * u * (3.0 - 2.0 * u))
    };
    // The whip (Heph 2026-12-18: "more spine-to-arm flow cohesion"): every move starts in the hips and the
    // joints above take it in turn, so the spine is already going when the shoulder starts and the hand comes
    // through last. The legs and the shoulders keep the keys' own time (the leap and the hits hang on them);
    // the hips, waist and chest run ahead of it, the forearms behind.
    let mut p = at(f);
    for (bone, lead) in [(PELVIS, 0.9), (TORSO, 0.65), (CHEST, 0.35), (HEAD, -0.2), (LOWER_R, -0.55), (LOWER_L, -0.55)] {
        p.turn[bone] = at(f + lead).turn[bone];
    }
    p.tail = false;
    p
}

/// What the game does to her through the kata at `t` seconds: (turn, rad; height off the ground, slices). The
/// kick is two full turns at the top of a long floating leap, done by frame 18 so the flying kick that follows is
/// seen side on; the high kick hops.
pub fn kata_motion(t: f32) -> (f32, f32) {
    // (in the keyed kata's frames, ten a second)
    let f = (t * 10.0).rem_euclid(KATA_FRAMES as f32 * 10.0 / KATA_FPS);
    let ease = |u: f32| u * u * (3.0 - 2.0 * u);
    // the captured jump spins her itself
    let spin = if keyed_kata() { ease(((f - 10.5) / 7.5).clamp(0.0, 1.0)) * 2.0 * std::f32::consts::TAU } else { 0.0 };
    let leap = ((f - 10.0) / 12.5).clamp(0.0, 1.0);
    let hop = ((f - 40.0) / 5.0).clamp(0.0, 1.0);
    (spin, 15.0 * (leap * std::f32::consts::PI).sin().max(0.0).powf(0.7) + 4.0 * (hop * std::f32::consts::PI).sin())
}

/// The kata's sheet size, and where her two braids and two sashes hang from in `pose` (figure space, front +y,
/// z in slices above the ground once the frame is grounded).
pub const KATA_SHEET: (usize, usize, usize) = (64, 64, 76);
pub fn monk_roots(pose: &Pose) -> [V3; 4] {
    let fig = person(&MONK, pose, &MID);
    if fig.roots.len() == 4 {
        let drop = folk::ground(&fig, KATA_SHEET.0, KATA_SHEET.1);
        return [0, 1, 2, 3].map(|i| sub(fig.roots[i], [0.0, 0.0, drop]));
    }
    let drop = grounded(&fig, KATA_SHEET.0, KATA_SHEET.1, KATA_SHEET.2).1;
    let head = [0.0, 0.3, 26.4];
    let mut out = [[0.0; 3]; 4];
    for (n, sx) in [-1.0f32, 1.0].iter().enumerate() {
        // (just under the ribbon of each high knot)
        let v = [sx * 6.2, head[1] - 1.5, head[2] + 1.2];
        out[n] = fig.carry.apply(on_head(v, head, MID.head()));
        out[2 + n] = fig.hips.apply([sx * 2.8 * MID.xy, -1.3 * MID.xy, 12.2 * MID.z]);
    }
    for r in &mut out {
        r[2] -= drop;
    }
    out
}

/// Her right and left hands and feet in `pose` (as `monk_roots`), for what her magic hangs on them.
pub fn monk_points(pose: &Pose) -> [V3; 4] {
    let fig = person(&MONK, pose, &MID);
    let drop = if fig.feats.is_empty() { grounded(&fig, KATA_SHEET.0, KATA_SHEET.1, KATA_SHEET.2).1 } else { folk::ground(&fig, KATA_SHEET.0, KATA_SHEET.1) };
    let mut out = [fig.hands[0], fig.hands[1], fig.feet[0], fig.feet[1]];
    for r in &mut out {
        r[2] -= drop;
    }
    out
}

/// The links of her braids (beads of hair down to a gold tie and a tuft) and sashes (silk, tapering): each link's
/// radius, hung LINK_GAP slices apart.
pub const BRAID: [f32; 13] = [2.0, 1.8, 2.0, 1.8, 2.0, 1.7, 1.9, 1.6, 1.8, 1.5, 1.7, 1.3, 1.5];
pub const SASH: [f32; 5] = [1.5, 1.4, 1.3, 1.1, 0.9];
pub const LINK_GAP: f32 = 2.6;
pub fn link(braid: bool, k: usize) -> Sheet {
    let (r, mat) = if braid { (BRAID[k], if k == BRAID.len() - 2 { Mat::Bronze } else { Mat::Hair }) } else { (SASH[k], Mat::Shirt) };
    let w = (2.0 * r).ceil() as usize + 2;
    let fig = Figure { parts: vec![ell([0.0, 0.0, w as f32 * 0.5], [r, r * 0.9, r * 1.1], mat)], face: vec![], face2: vec![], feats: vec![], roots: vec![], head: [0.0, 0.0, -100.0], carry: Rigid::ID, hips: Rigid::ID, hands: [[0.0; 3]; 2], marks: [[0.0; 3]; 2], feet: [[0.0; 3]; 2], bones: vec![], pal: MONK.pal };
    fig.sheet(w, w, w + 1)
}

/// The White Mage's casting, to stand beside the Black Mage's (Heph 2026-12-18: "They should pull from the same
/// aesthetic but tweak it to say different things"): the same three beats on the same clock (CAST_TIMES), but
/// where he wheels and lunges she is upright and slow. She draws the crook in and bows her head over it, swaying;
/// lifts it high in both hands, rising on her toes, face turned up; then opens her arms wide and lets it pour
/// out; and settles. Her braids are spring chains too.
pub fn bless_kata(k: usize) -> Pose {
    let f = (k % CAST_FRAMES) as f32;
    let mut rest = stance("white-mage", 0);
    rest.tail = false;
    rest.shift = [0.0; 3];
    let pray = |sway: f32| {
        let mut p = rest;
        p.shift = [1.0 * sway, 0.0, 0.0];
        p.turn[TORSO] = [-0.12, -0.08 * sway, 0.0];
        p.turn[HEAD] = [-0.4, 0.1 * sway, 0.0];
        p.turn[UPPER_R] = [0.7, -0.4, 0.0];
        p.turn[LOWER_R] = [1.3, 0.0, 0.4];
        p.turn[TOOL] = [-2.0, 0.0, -0.4];
        p.turn[UPPER_L] = [0.7, 0.5, 0.0];
        p.turn[LOWER_L] = [1.4, 0.0, -0.6];
        p.mood = Mood::Shut;
        p.lift = 0.2;
        p
    };
    let mut raise = rest;
    raise.turn[FOOT_R] = [-0.7, 0.0, 0.3];
    raise.turn[FOOT_L] = [-0.7, 0.0, -0.3];
    raise.turn[TORSO] = [0.2, 0.0, 0.0];
    raise.turn[HEAD] = [0.4, 0.0, 0.0];
    raise.turn[UPPER_R] = [2.5, 0.2, 0.0];
    raise.turn[LOWER_R] = [0.3, 0.0, 0.0];
    raise.turn[TOOL] = [-2.8, 0.0, 0.0];
    raise.turn[UPPER_L] = [2.4, -0.2, 0.0];
    raise.turn[LOWER_L] = [0.4, 0.0, 0.0];
    raise.mood = Mood::Shut;
    raise.lift = 0.6;
    let open = |w: f32| {
        let mut p = raise;
        p.turn[TORSO] = [0.3, 0.0, 0.0];
        p.turn[HEAD] = [0.45, 0.0, 0.0];
        p.turn[UPPER_R] = [0.9, 1.2 + 0.1 * w, 0.0];
        p.turn[LOWER_R] = [0.2, 0.0, 0.0];
        p.turn[TOOL] = [-1.1, 0.0, 0.0];
        p.turn[UPPER_L] = [0.9, -1.2 - 0.1 * w, 0.0];
        p.turn[LOWER_L] = [0.2, 0.0, 0.0];
        p.mood = Mood::Open;
        p.lift = 1.0;
        p
    };
    let keys: Vec<(f32, Pose)> = vec![
        (0.0, rest), (5.0, rest), (10.0, pray(0.0)), (15.0, pray(1.0)), (21.0, pray(-1.0)), (27.0, pray(0.0)), (33.0, raise), (35.0, raise),
        (38.0, open(0.0)), (43.0, open(1.0)), (48.0, open(0.0)), (56.0, rest),
    ];
    let n = keys.iter().rposition(|key| key.0 <= f).unwrap_or(0).min(keys.len() - 2);
    let u = ((f - keys[n].0) / (keys[n + 1].0 - keys[n].0)).clamp(0.0, 1.0);
    let mut p = blend(&keys[n].1, &keys[n + 1].1, u * u * (3.0 - 2.0 * u));
    p.mood = if u < 0.5 { keys[n].1.mood } else { keys[n + 1].1.mood };
    p.tail = false;
    p
}

/// Where her two braids hang from in `pose`, then the top of her head.
pub fn bless_roots(pose: &Pose) -> [V3; 3] {
    let fig = person(&WHITE_MAGE, pose, &MID);
    if fig.roots.len() == 2 {
        let drop = folk::ground(&fig, CAST_SHEET.0, CAST_SHEET.1);
        return [sub(fig.roots[0], [0.0, 0.0, drop]), sub(fig.roots[1], [0.0, 0.0, drop]), sub(add(fig.head, [0.0, 0.0, 9.0]), [0.0, 0.0, drop])];
    }
    let drop = grounded(&fig, CAST_SHEET.0, CAST_SHEET.1, CAST_SHEET.2).1;
    let head = [0.0, 0.3, 26.4];
    let mut out = [[0.0; 3]; 3];
    for (n, sx) in [-1.0f32, 1.0].iter().enumerate() {
        out[n] = fig.carry.apply(on_head([sx * 5.3, head[1] - 1.4, head[2] - 3.2], head, MID.head()));
    }
    out[2] = add(fig.head, [0.0, 0.0, 6.0]);
    for r in &mut out {
        r[2] -= drop;
    }
    out
}
pub const BLESS_BRAID: [f32; 8] = [2.0, 1.8, 1.9, 1.7, 1.8, 1.5, 1.3, 1.4];
pub fn bless_link(k: usize) -> Sheet {
    let r = BLESS_BRAID[k];
    let w = (2.0 * r).ceil() as usize + 2;
    let mat = if k == BLESS_BRAID.len() - 2 { Mat::Bronze } else { Mat::Hair };
    let fig = Figure { parts: vec![ell([0.0, 0.0, w as f32 * 0.5], [r, r * 0.9, r * 1.1], mat)], face: vec![], face2: vec![], feats: vec![], roots: vec![], head: [0.0, 0.0, -100.0], carry: Rigid::ID, hips: Rigid::ID, hands: [[0.0; 3]; 2], marks: [[0.0; 3]; 2], feet: [[0.0; 3]; 2], bones: vec![], pal: WHITE_MAGE.pal };
    fig.sheet(w, w, w + 1)
}

/// The Black Mage's casting (Heph 2026-12-18: "sweeping conjuring moves that look like tai chi, followed by
/// absurdly over-the-top sfx"; tai chi gathers the energy, it weaves and widens into spinning spell circles, the
/// effect blasts out of the circles; his hair and robes react to what he casts). Frame `k` of CAST_FRAMES at
/// CAST_FPS: he sinks into a wide stance and floats his arms up; "cloud hands", both arms wheeling in big opposed
/// circles as his weight rolls from foot to foot; gathers a ball low at his belly, sinking deep; sweeps it up and
/// round overhead; lunges and thrusts wand and palm out, holding against the recoil; and settles. `fire`: a cone
/// blown from his hands (the robe streams back); otherwise lightning (the robe lifts and flares with the charge).
pub const CAST_FRAMES: usize = 56;
pub const CAST_FPS: f32 = 10.0;
/// When (s) the ground circle wakes, the standing circles open, the blast starts and ends.
pub const CAST_TIMES: [f32; 4] = [0.9, 2.9, 3.5, 4.8];
pub const CAST_SHEET: (usize, usize, usize) = (64, 64, 84);
pub fn cast_kata(k: usize, fire: bool) -> Pose {
    let f = (k % CAST_FRAMES) as f32;
    let horse = |wide: f32, bend: f32| {
        let mut p = Pose { tail: false, ..Pose::default() };
        p.turn[THIGH_R] = [bend, wide, 0.0];
        p.turn[THIGH_L] = [bend, -wide, 0.0];
        p.turn[SHIN_R] = [-2.0 * bend, -wide * 0.45, 0.0];
        p.turn[SHIN_L] = [-2.0 * bend, wide * 0.45, 0.0];
        p.turn[FOOT_R] = [bend, -wide * 0.55, 0.5];
        p.turn[FOOT_L] = [bend, wide * 0.55, -0.5];
        p
    };
    let mut rest = stance("black-mage", 0);
    rest.tail = false;
    let mut up = horse(0.45, 0.35);
    up.turn[UPPER_R] = [1.4, 0.3, 0.0];
    up.turn[UPPER_L] = [1.4, -0.3, 0.0];
    up.turn[LOWER_R] = [0.2, 0.0, 0.0];
    up.turn[LOWER_L] = [0.2, 0.0, 0.0];
    up.turn[TOOL] = [0.6, 0.0, 0.0];
    // cloud hands at angle `a`: the arms wheel half a turn apart, the waist turns after them, the weight rolls
    let cloud = |a: f32| {
        let mut p = horse(0.5, 0.45 + 0.1 * (2.0 * a).cos());
        let (sn, cs) = a.sin_cos();
        p.shift = [2.4 * sn, 0.0, 0.0];
        p.turn[PELVIS] = [0.0, 0.0, 0.25 * sn];
        p.turn[TORSO] = [-0.1, 0.0, 0.55 * sn];
        p.turn[HEAD] = [0.05, 0.0, 0.3 * sn];
        p.turn[UPPER_R] = [1.15 + 0.75 * cs, 0.55 + 0.6 * sn, 0.0];
        p.turn[LOWER_R] = [0.55 - 0.3 * cs, 0.0, 0.3];
        p.turn[UPPER_L] = [1.15 - 0.75 * cs, -0.55 + 0.6 * sn, 0.0];
        p.turn[LOWER_L] = [0.55 + 0.3 * cs, 0.0, -0.3];
        p.turn[TOOL] = [0.8, 0.0, 0.0];
        p.lift = 0.25;
        p
    };
    let mut ball = horse(0.6, 0.7);
    ball.shift = [0.0, -0.6, 0.0];
    ball.turn[TORSO] = [-0.3, 0.0, 0.0];
    ball.turn[HEAD] = [0.25, 0.0, 0.0];
    ball.turn[UPPER_R] = [0.5, -0.25, 0.0];
    ball.turn[LOWER_R] = [1.0, 0.0, 0.5];
    ball.turn[UPPER_L] = [0.75, 0.25, 0.0];
    ball.turn[LOWER_L] = [0.6, 0.0, -0.5];
    ball.turn[TOOL] = [0.4, 0.0, 0.0];
    ball.lift = 0.7;
    let mut high = horse(0.5, 0.2);
    high.turn[TORSO] = [0.25, 0.0, 0.0];
    high.turn[HEAD] = [0.3, 0.0, 0.0];
    high.turn[UPPER_R] = [2.5, 0.75, 0.0];
    high.turn[UPPER_L] = [2.5, -0.75, 0.0];
    high.turn[LOWER_R] = [0.2, 0.0, 0.0];
    high.turn[LOWER_L] = [0.2, 0.0, 0.0];
    high.lift = 1.0;
    // the release: a long lunge, wand and palm thrust out level; `recoil` rocks him back on it
    let push = |recoil: f32| {
        let mut p = horse(0.3, 0.3);
        p.turn[THIGH_R] = [1.0, 0.35, 0.0];
        p.turn[SHIN_R] = [-1.15, 0.0, 0.0];
        p.turn[FOOT_R] = [0.15, 0.0, 0.2];
        p.turn[THIGH_L] = [-0.75, -0.3, 0.0];
        p.turn[SHIN_L] = [-0.25, 0.0, 0.0];
        p.turn[FOOT_L] = [0.7, 0.0, -0.6];
        p.shift = [0.0, 2.6 - 1.6 * recoil, 0.0];
        p.turn[TORSO] = [-0.4 + 0.3 * recoil, 0.0, 0.0];
        p.turn[HEAD] = [0.3 - 0.2 * recoil, 0.0, 0.0];
        p.turn[UPPER_R] = [1.6, 0.15, 0.0];
        p.turn[LOWER_R] = [0.0; 3];
        p.turn[UPPER_L] = [1.5, -0.25, 0.0];
        p.turn[LOWER_L] = [0.1, 0.0, 0.0];
        p.turn[TOOL] = [1.3, 0.0, 0.0];
        if fire {
            p.blow = 1.0;
        } else {
            p.lift = 1.0;
        }
        p
    };
    let tau = std::f32::consts::TAU;
    let keys: Vec<(f32, Pose)> = vec![
        (0.0, rest), (4.0, up), (7.0, cloud(0.0)), (9.0, cloud(tau * 0.125)), (11.0, cloud(tau * 0.25)), (13.0, cloud(tau * 0.375)),
        (15.0, cloud(tau * 0.5)), (17.0, cloud(tau * 0.625)), (19.0, cloud(tau * 0.75)), (21.0, cloud(tau * 0.875)), (23.0, cloud(tau)),
        (26.0, ball), (29.0, ball), (32.0, high), (33.5, high), (35.0, push(0.0)), (37.0, push(1.0)), (47.0, push(0.6)), (56.0, rest),
    ];
    let n = keys.iter().rposition(|key| key.0 <= f).unwrap_or(0).min(keys.len() - 2);
    let u = ((f - keys[n].0) / (keys[n + 1].0 - keys[n].0)).clamp(0.0, 1.0);
    let mut p = blend(&keys[n].1, &keys[n + 1].1, u * u * (3.0 - 2.0 * u));
    p.tail = false;
    p
}

/// Where his three long locks hang from in `pose` (as `monk_roots`), then his right and left hands.
pub fn mage_roots(pose: &Pose) -> [V3; 5] {
    let fig = person(&BLACK_MAGE, pose, &MID);
    if fig.roots.len() == 3 {
        let drop = folk::ground(&fig, CAST_SHEET.0, CAST_SHEET.1);
        let r = [fig.roots[0], fig.roots[1], fig.roots[2], fig.hands[0], fig.hands[1]];
        return r.map(|v| sub(v, [0.0, 0.0, drop]));
    }
    let drop = grounded(&fig, CAST_SHEET.0, CAST_SHEET.1, CAST_SHEET.2).1;
    let head = [0.0, 0.3, 26.4];
    let mut out = [[0.0; 3]; 5];
    for (n, dx) in [-2.8f32, 0.0, 2.8].iter().enumerate() {
        out[n] = fig.carry.apply(on_head([*dx, head[1] - 3.9, head[2] - 1.0], head, MID.head()));
    }
    out[3] = fig.hands[0];
    out[4] = fig.hands[1];
    for r in &mut out {
        r[2] -= drop;
    }
    out
}
/// The Red Mage's right hand, her blade's tip and the middle of her board in a pose (sheet px from the sheet's
/// middle, slices up from the ground), for what her spells hang on them.
pub fn red_roots(pose: &Pose) -> [V3; 3] {
    let fig = person(&RED_MAGE, pose, &MID);
    let drop = if fig.feats.is_empty() { grounded(&fig, CAST_SHEET.0, CAST_SHEET.1, CAST_SHEET.2).1 } else { folk::ground(&fig, CAST_SHEET.0, CAST_SHEET.1) };
    let mut out = [fig.hands[0], fig.marks[0], fig.marks[1]];
    for r in &mut out {
        r[2] -= drop;
    }
    out
}
pub const MAGE_LOCK: [f32; 7] = [2.6, 2.5, 2.4, 2.2, 2.0, 1.7, 1.3];
pub fn mage_lock(k: usize) -> Sheet {
    let r = MAGE_LOCK[k];
    let w = (2.0 * r).ceil() as usize + 2;
    let fig = Figure { parts: vec![ell([0.0, 0.0, w as f32 * 0.5], [r, r * 0.8, r * 1.1], Mat::Hair)], face: vec![], face2: vec![], feats: vec![], roots: vec![], head: [0.0, 0.0, -100.0], carry: Rigid::ID, hips: Rigid::ID, hands: [[0.0; 3]; 2], marks: [[0.0; 3]; 2], feet: [[0.0; 3]; 2], bones: vec![], pal: BLACK_MAGE.pal };
    fig.sheet(w, w, w + 1)
}

/// The Red Mage's moves (Heph 2026-12-18: "utter solidity. Big blocks, big hits, big stompy steps, big aura
/// farming"). Frame `k` of RED_FRAMES at RED_FPS: two stomping steps (knee hauled high, the foot driven down, the
/// whole body dropping onto it); the block (sunk behind the board, shoved out to arm's length and held dead
/// still); a long wind-up and one chop from overhead, held on the hit; then she stands tall, blade to the sky,
/// and lets the aura burn. RED_TIMES: (s) each stomp lands, the block takes its hit, the chop lands, the aura
/// starts and ends.
pub const RED_FRAMES: usize = 60;
pub const RED_FPS: f32 = 10.0;
pub const RED_TIMES: [f32; 6] = [0.9, 1.7, 2.6, 3.7, 4.4, 5.6];
pub fn red_kata(k: usize) -> Pose {
    let f = (k % RED_FRAMES) as f32;
    let rest = stance("red-mage", 0);
    let with = |base: &Pose, list: &[(usize, [f32; 3])], shift: V3| {
        let mut p = *base;
        for (bone, t) in list {
            p.turn[*bone] = *t;
        }
        p.shift = shift;
        p
    };
    // a knee hauled up (the body rising on the other leg), then driven down and sunk onto
    let up_r = with(&rest, &[(THIGH_R, [1.5, 0.35, 0.0]), (SHIN_R, [-1.5, 0.0, 0.0]), (FOOT_R, [0.2, 0.0, 0.0]), (THIGH_L, [0.1, -0.3, 0.0]), (SHIN_L, [-0.2, 0.0, 0.0]), (FOOT_L, [0.1, 0.0, -0.5]), (TORSO, [0.12, 0.0, 0.0])], [-1.0, 0.0, 0.0]);
    let down_r = with(&rest, &[(THIGH_R, [0.95, 0.6, 0.0]), (SHIN_R, [-1.3, -0.2, 0.0]), (FOOT_R, [0.35, 0.0, 0.4]), (THIGH_L, [0.15, -0.7, 0.0]), (SHIN_L, [-0.9, 0.3, 0.0]), (FOOT_L, [0.75, 0.0, -0.6]), (TORSO, [-0.3, 0.0, 0.0]), (HEAD, [0.15, 0.0, 0.3])], [1.2, 1.4, 0.0]);
    let up_l = with(&rest, &[(THIGH_L, [1.5, -0.35, 0.0]), (SHIN_L, [-1.5, 0.0, 0.0]), (FOOT_L, [0.2, 0.0, 0.0]), (THIGH_R, [0.1, 0.3, 0.0]), (SHIN_R, [-0.2, 0.0, 0.0]), (FOOT_R, [0.1, 0.0, 0.5]), (TORSO, [0.12, 0.0, 0.0])], [1.0, 0.0, 0.0]);
    let down_l = with(&rest, &[(THIGH_L, [0.95, -0.6, 0.0]), (SHIN_L, [-1.3, 0.2, 0.0]), (FOOT_L, [0.35, 0.0, -0.4]), (THIGH_R, [0.15, 0.7, 0.0]), (SHIN_R, [-0.9, -0.3, 0.0]), (FOOT_R, [0.75, 0.0, 0.6]), (TORSO, [-0.3, 0.0, 0.0]), (HEAD, [0.15, 0.0, 0.3])], [-1.2, 1.4, 0.0]);
    // the block: very low and wide; the upper arm out level and the forearm hanging from it, so the board stands
    // upright at arm's length; `hit` rocks her back a finger's width, no more
    let block = |hit: f32| {
        with(
            &rest,
            &[
                (THIGH_R, [0.85, 0.8, 0.0]), (THIGH_L, [0.85, -0.8, 0.0]), (SHIN_R, [-1.7, -0.36, 0.0]), (SHIN_L, [-1.7, 0.36, 0.0]),
                (FOOT_R, [0.85, -0.44, 0.6]), (FOOT_L, [0.85, 0.44, -0.6]), (PELVIS, [0.0, 0.0, -0.5]), (TORSO, [-0.3 + 0.12 * hit, 0.0, 0.0]),
                (HEAD, [0.1, 0.0, 0.5]), (UPPER_L, [1.0, 0.15, 0.0]), (LOWER_L, [-0.7, -0.15, 0.0]), (UPPER_R, [-0.6, 0.5, 0.0]), (LOWER_R, [0.9, 0.0, 0.0]),
            ],
            [0.0, 1.6 - 0.9 * hit, 0.0],
        )
    };
    let wind = with(&rest, &[(TORSO, [0.3, 0.0, 0.45]), (HEAD, [0.0, 0.0, -0.3]), (UPPER_R, [3.0, 0.5, 0.0]), (LOWER_R, [0.6, 0.0, 0.0]), (TOOL, [0.9, 0.0, 0.0]), (UPPER_L, [0.5, 0.2, 0.0]), (LOWER_L, [-0.8, -0.2, 0.0])], [0.0, -1.2, 0.0]);
    let chop = with(
        &rest,
        &[
            (THIGH_R, [1.05, 0.5, 0.0]), (SHIN_R, [-1.3, -0.2, 0.0]), (FOOT_R, [0.25, 0.0, 0.4]), (THIGH_L, [-0.5, -0.6, 0.0]), (SHIN_L, [-0.5, 0.3, 0.0]), (FOOT_L, [0.9, 0.0, -0.6]),
            (PELVIS, [0.0, 0.0, 0.2]), (TORSO, [-0.55, 0.0, -0.3]), (HEAD, [0.4, 0.0, 0.0]), (UPPER_R, [1.0, 0.1, 0.0]), (LOWER_R, [0.0; 3]), (TOOL, [1.5, 0.0, 0.0]),
            (UPPER_L, [-0.2, -0.45, 0.0]), (LOWER_L, [0.75, 0.45, 0.0]),
        ],
        [0.0, 2.6, 0.0],
    );
    let aura = |w: f32| {
        with(
            &rest,
            &[
                (THIGH_R, [0.08, 0.5, 0.0]), (THIGH_L, [0.08, -0.5, 0.0]), (SHIN_R, [-0.16, -0.22, 0.0]), (SHIN_L, [-0.16, 0.22, 0.0]), (FOOT_R, [0.08, -0.28, 0.6]), (FOOT_L, [0.08, 0.28, -0.6]),
                (PELVIS, [0.0; 3]), (TORSO, [0.22 + 0.04 * w, 0.0, 0.0]), (HEAD, [0.3, 0.0, 0.0]), (UPPER_R, [2.9, 0.45, 0.0]), (LOWER_R, [0.1, 0.0, 0.0]), (TOOL, [3.0, 0.0, 0.0]),
                (UPPER_L, [0.3, -0.3, 0.0]), (LOWER_L, [-0.5, 0.3, 0.0]),
            ],
            [0.0; 3],
        )
    };
    // snappy: (frame, pose, hold) - blows land in a frame or two and are then held dead still (Slynyrd's hammer:
    // a long anticipation, three fast frames, a long follow-through)
    let keys: Vec<(f32, Pose)> = vec![
        (0.0, rest), (3.0, rest), (7.0, up_r), (8.0, up_r), (9.0, down_r), (12.0, down_r), (15.0, up_l), (16.0, up_l), (17.0, down_l), (20.0, down_l),
        (23.0, block(0.0)), (26.0, block(0.0)), (26.5, block(1.0)), (28.0, block(0.0)), (30.0, block(0.0)), (35.0, wind), (36.0, wind), (37.0, chop), (43.0, chop),
        (46.0, aura(0.0)), (51.0, aura(1.0)), (56.0, aura(0.0)), (60.0, rest),
    ];
    let n = keys.iter().rposition(|key| key.0 <= f).unwrap_or(0).min(keys.len() - 2);
    let u = ((f - keys[n].0) / (keys[n + 1].0 - keys[n].0)).clamp(0.0, 1.0);
    blend(&keys[n].1, &keys[n + 1].1, u * u * (3.0 - 2.0 * u))
}

/// A bearing: how someone carries themselves. The same walk cycle, shaped by these, makes a different person
/// (Heph 2026-12-18: "heart": a smith with sass and a swing in her hip; a white mage who timidly grips her staff
/// and runs on her tiptoes with her eyes closed).
#[derive(Clone, Copy)]
pub struct Bearing {
    /// Hip roll over the standing leg (rad), the shoulders countering it.
    pub sway: f32,
    /// Torso pitch: + chest out and back, - hunched forward.
    pub lean: f32,
    /// Head pitch: + chin up, - looking down.
    pub chin: f32,
    /// Leg swing (rad) and knee lift.
    pub stride: f32,
    pub knee: f32,
    /// Up and down with each step (slices).
    pub bounce: f32,
    /// Heels up (rad of foot pitch, toes down).
    pub tiptoe: f32,
    /// Feet placed toward the middle line (rad of thigh roll): a runway walk.
    pub cross: f32,
    /// Arm swing (rad).
    pub arms: f32,
    /// The left hand on the hip.
    pub hip_hand: bool,
    /// Both hands clutching the tool upright before the chest.
    pub clutch: bool,
    pub mood: Mood,
}

/// Sass: a slow, proud, cross-stepping strut, hips rolling, chin up, the free hand on her hip, a smirk.
pub const SASSY: Bearing = Bearing { sway: 0.24, lean: 0.12, chin: 0.12, stride: 0.42, knee: 0.7, bounce: 0.5, tiptoe: 0.0, cross: 0.12, arms: 0.3, hip_hand: true, clutch: false, mood: Mood::Smirk };
/// Graceful (the Monk wandering): long light steps on the toes down one line, hips and arms swinging loosely.
pub const GRACE: Bearing = Bearing { sway: 0.14, lean: 0.06, chin: 0.06, stride: 0.58, knee: 0.75, bounce: 0.8, tiptoe: 0.4, cross: 0.14, arms: 0.55, hip_hand: false, clutch: false, mood: Mood::Open };
/// Timid: quick little steps on tiptoe, hunched over the tool hugged to the chest, head down, eyes shut.
pub const TIMID: Bearing = Bearing { sway: 0.0, lean: -0.22, chin: -0.18, stride: 0.3, knee: 1.1, bounce: 1.0, tiptoe: 0.55, cross: 0.0, arms: 0.0, hip_hand: false, clutch: true, mood: Mood::Shut };

/// Calm (the mages crossing a meadow): unhurried even steps, upright, the arms barely swinging.
pub const CALM: Bearing = Bearing { sway: 0.07, lean: 0.03, chin: 0.02, stride: 0.42, knee: 0.6, bounce: 0.5, tiptoe: 0.1, cross: 0.04, arms: 0.22, hip_hand: false, clutch: false, mood: Mood::Open };
/// Stomp (the Red Mage): short heavy flat-footed steps, hunched a little into them, the whole body dropping on each.
pub const STOMP: Bearing = Bearing { sway: 0.12, lean: -0.08, chin: 0.0, stride: 0.4, knee: 0.95, bounce: 1.1, tiptoe: 0.0, cross: 0.0, arms: 0.2, hip_hand: false, clutch: false, mood: Mood::Open };

/// Frame `k` of 8 of a walk carried with bearing `b`.
pub fn gait(k: usize, b: &Bearing) -> Pose {
    let a = k as f32 / 8.0 * std::f32::consts::TAU;
    let (s, c) = a.sin_cos();
    let mut p = Pose::default();
    p.mood = b.mood;
    p.tail = false;
    // tiptoe lifts the whole body by the heel's rise
    p.shift = [-6.0 * b.sway * s, 0.0, b.bounce * (c.abs() - 1.0) + b.tiptoe * 2.2];
    // the hip rolls out over whichever leg stands (the left stands as s > 0); the chest counters it
    p.turn[PELVIS] = [0.0, b.sway * s, 0.12 * b.sway * s / 0.2];
    p.turn[TORSO] = [b.lean, -0.7 * b.sway * s, 0.1 * s * (1.0 - b.sway * 3.0).max(0.0)];
    p.turn[HEAD] = [b.chin - b.lean * 0.3, -0.3 * b.sway * s, -0.08 * s];
    p.turn[THIGH_L] = [b.stride * s, b.cross - b.sway * s * 0.6, 0.0];
    p.turn[THIGH_R] = [-b.stride * s, -b.cross - b.sway * s * 0.6, 0.0];
    p.turn[SHIN_L] = [-b.knee * c.max(0.0) - 0.1, 0.0, 0.0];
    p.turn[SHIN_R] = [-b.knee * (-c).max(0.0) - 0.1, 0.0, 0.0];
    p.turn[FOOT_L] = [0.4 * c.max(0.0) * (1.0 - b.tiptoe) - b.tiptoe, -b.cross, 0.0];
    p.turn[FOOT_R] = [0.4 * (-c).max(0.0) * (1.0 - b.tiptoe) - b.tiptoe, b.cross, 0.0];
    p.turn[UPPER_L] = [-b.arms * s, -0.08, 0.0];
    p.turn[UPPER_R] = [b.arms * s, 0.08, 0.0];
    p.turn[LOWER_L] = [0.5, 0.0, 0.0];
    p.turn[LOWER_R] = [0.5, 0.0, 0.0];
    p.tool_on = TORSO;
    p.turn[TOOL] = SLUNG;
    if b.hip_hand {
        // elbow out, the hand back on the hip
        p.turn[UPPER_L] = [0.15, -0.75, 0.0];
        p.turn[LOWER_L] = [0.3, 1.7, 0.0];
    }
    if b.clutch {
        // both forearms up before the chest, the tool upright between them
        let w = 0.06 * s;
        p.turn[UPPER_L] = [0.45 + w, 0.7, 0.0];
        p.turn[UPPER_R] = [0.45 - w, -0.7, 0.0];
        p.turn[LOWER_L] = [1.5, 0.0, -1.0];
        p.turn[LOWER_R] = [1.5, 0.0, 1.0];
        p.tool_on = LOWER_R;
        p.turn[TOOL] = CLUTCHED;
    }
    p
}

/// The tool's turn when hugged to the chest, head up under the chin (on the right forearm raised by `gait`'s clutch).
pub const CLUTCHED: [f32; 3] = [0.6, -0.6, 0.0];

/// The hammer's turn about the right hand's rest place when slung on the back (tool riding the torso).
pub const SLUNG: [f32; 3] = [-1.9, -0.6, 0.0];

/// Where the Smith's tail leaves its root, in the figure's own space at rest (front +y), and how thick each lock of
/// the hanging chain is: the game hangs `lock(k)` objects from here as a spring chain.
pub fn tail_root() -> V3 {
    [0.0, -8.3, 27.4]
}

/// The tail's root in `pose`: carried with the head (a hunch, a sway, a bounce, rising on tiptoe).
pub fn tail_root_in(pose: &Pose) -> V3 {
    smith(pose).carry.apply(tail_root())
}
/// A figure's sheet with its lowest voxel set on the ground (a bent-legged run or a tiptoe must not float), and how
/// many slices it was dropped by (what hangs from it, like the tail's root, drops with it).
pub fn grounded(fig: &Figure, w: usize, h: usize, count: usize) -> (Sheet, f32) {
    let mut s = fig.sheet(w, h, count);
    let filled = |s: &Sheet, z: usize| (0..h).any(|y| (0..w).any(|x| s.rgba[((y * w * count) + z * w + x) * 4 + 3] > 0));
    let drop = (0..count).find(|&z| filled(&s, z)).unwrap_or(0);
    if drop > 0 {
        for y in 0..h {
            let row = y * w * count * 4;
            for buf in [&mut s.rgba, &mut s.normals] {
                buf.copy_within(row + drop * w * 4..row + w * count * 4, row);
                buf[row + (count - drop) * w * 4..row + w * count * 4].fill(0);
            }
        }
    }
    (s, drop as f32)
}

/// The same for a build: the root rides the head, which sits higher on a taller body.
pub fn tail_root_as(pose: &Pose, build: &Build) -> V3 {
    let up = build.head()[2] - CHIBI.head()[2];
    smith_as(pose, build).carry.apply(add(tail_root(), [0.0, 0.0, up]))
}
pub const LOCKS: [f32; 5] = [3.0, 3.0, 2.6, 2.0, 1.2];
/// Slices between one lock's middle and the next.
pub const LOCK_GAP: f32 = 3.0;

/// One lock of hair: a blob a little wider than deep (two strands side by side), shaded like the figure's hair.
pub fn lock(k: usize) -> Sheet {
    let r = LOCKS[k];
    let w = (2.0 * (r + 1.0)).ceil() as usize + 2;
    let h = (2.0 * r).ceil() as usize + 2;
    let c = (2.0 * r).ceil() as usize + 2;
    let fig = Figure { parts: vec![ell([0.0, 0.0, c as f32 * 0.5], [r + 0.9, r, r * 0.95], Mat::Hair)], face: vec![], face2: vec![], feats: vec![], roots: vec![], head: [0.0, 0.0, -100.0], carry: Rigid::ID, hips: Rigid::ID, hands: [[0.0; 3]; 2], marks: [[0.0; 3]; 2], feet: [[0.0; 3]; 2], bones: vec![], pal: SMITH.pal };
    fig.sheet(w, h, c)
}

/// A motion capture clip retargeted onto the folk skeleton by tools/mocap.py (Heph 2026-12-20: "find you real
/// animations"; sources and credits in examples/novum/mocap/CREDITS.md): one line a frame, root travel (dx, dy,
/// dz in slices, played in place: the game moves the body) then pitch, roll, yaw for each bone in order.
pub struct Clip {
    pub frames: Vec<(Pose, V3)>,
    pub fps: f32,
}

impl Clip {
    pub fn parse(text: &str, fps: f32) -> Clip {
        let mut frames = vec![];
        for line in text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            let v: Vec<f32> = line.split_whitespace().map(|x| x.parse().unwrap_or(0.0)).collect();
            let mut p = Pose { tail: false, exact: true, ..Pose::default() };
            for b in 0..BONES {
                p.turn[b] = [v[3 + 3 * b], v[4 + 3 * b], v[5 + 3 * b]];
            }
            frames.push((p, [v[0], v[1], v[2]]));
        }
        Clip { frames, fps }
    }
    /// The pose at frame `k` (wrapping).
    pub fn pose(&self, k: usize) -> Pose {
        self.frames[k % self.frames.len()].0
    }
}

/// The Monk's front kick from CMU subject 135 (karate), take 4, 2.5 s to 4.2 s.
pub fn front_kick() -> Clip {
    Clip::parse(include_str!("mocap/front-kick.txt"), 20.0)
}
