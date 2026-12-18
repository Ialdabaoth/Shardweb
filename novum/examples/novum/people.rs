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
    for x in -9..=-4 {
        left.push((x, 0, LASH));
    }
    left.push((-10, 0, LASH));
    left.push((-9, -1, LASH));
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
        (-5, 0, LASH), (-4, 0, LASH), (-3, 0, LASH),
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
        Mood::Shut => vec![(-5, -2, LASH), (-4, -1, LASH), (-3, -1, LASH), (-5, -3, BLUSH), (-4, -3, BLUSH), (-3, -3, BLUSH)],
        // the lid drawn half over the iris: lash on the shine's row, the iris below
        Mood::Smirk => vec![(-5, -1, LASH), (-4, -1, LASH), (-3, -1, LASH), (-4, -2, iris[1]), (-3, -2, iris[2]), (-5, -3, BLUSH)],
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
    fn ramp(self) -> &'static Ramp {
        match self {
            Mat::Skin => &SKIN,
            Mat::Hair => &AUBURN,
            Mat::Shirt => &CREAM,
            Mat::Apron => &LEATHER,
            Mat::Trousers => &SLATE,
            Mat::Boots | Mat::Gloves => &DARK_LEATHER,
            Mat::Bronze => &BRONZE,
            Mat::Iron => &IRON,
            Mat::Wood => &WOOD,
            Mat::Glass | Mat::Gem => &GLASS,
        }
    }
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
            Shape::Moved(..) => unreachable!("map before moving"),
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
        }
    }
}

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
pub const BONES: usize = 14;
/// Each bone's parent (the pelvis has none), in an order where a parent comes before its children.
const PARENT: [usize; BONES] = [usize::MAX, PELVIS, TORSO, TORSO, UPPER_R, TORSO, UPPER_L, PELVIS, THIGH_R, SHIN_R, PELVIS, THIGH_L, SHIN_L, LOWER_R];

/// A pose: each bone's turn about its pivot, as (pitch: about x, + swings a hanging limb forward; roll: about y,
/// + tips toward +x; yaw: about z, + turns toward the right hand), and the whole body's shift. `tool_on`: the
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
}

impl Default for Pose {
    fn default() -> Pose {
        Pose { turn: [[0.0; 3]; BONES], shift: [0.0; 3], tool_on: LOWER_R, tail: true, mood: Mood::Open }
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
    for b in 0..BONES {
        let local = Rigid::about(pivots[b], pose.turn[b]);
        let parent = if b == TOOL { pose.tool_on } else { PARENT[b] };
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
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

impl Figure {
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
                    let p = centre(x as usize, y as usize, z as usize);
                    // the normal of the part that holds the voxel, alone: each part is shaded as one simple form
                    // (one lit side, one shaded), not speckled by its neighbours
                    let part = &self.parts[holder[at(x as usize, y as usize, z as usize)]].shape;
                    let e = 0.7 / r;
                    let n = unit([
                        part.d(add(p, [e, 0.0, 0.0])) - part.d(sub(p, [e, 0.0, 0.0])),
                        part.d(add(p, [0.0, e, 0.0])) - part.d(sub(p, [0.0, e, 0.0])),
                        part.d(add(p, [0.0, 0.0, e])) - part.d(sub(p, [0.0, 0.0, e])),
                    ]);
                    // trim: only the bottom hem of trimmed cloth (bronze is an accent, not a border)
                    let edge = m.trimmed() && get(x, y, z - 1) != Some(m) && get(x, y, z + 1) == Some(m);
                    // the whole ramp, dark to light: deep darks anchor the figure, the lights are few
                    let ramp = if edge { &BRONZE } else { m.ramp() };
                    // shade from what hangs over it: the fringe on the brow, the chin on the neck, the head on the
                    // shoulders, the bib on the belly (solid voxels of another part above, and above toward the front)
                    let me = holder[at(x as usize, y as usize, z as usize)];
                    let mut above = 0;
                    for k in 1..=6 {
                        for dy in [0, 1, 2] {
                            let (ux, uy, uz) = (x, y + dy * k / 3, z + k);
                            if get(ux, uy, uz).is_some_and(|o| o != Mat::Gem) && holder[at(ux as usize, uy as usize, uz as usize)] != me && get(ux, uy, uz) != Some(m) {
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
            let top = hz + up + (v as f32 * 1.5).round() as i32;
            let bottom = hz + up + ((v - 1) as f32 * 1.5).round() as i32 + 1;
            for z in bottom.min(top)..=top {
                if let Some(y) = (back..h as i32).rev().find(|&y| get(x, y, z).is_some()) {
                    for b in 0..2 {
                        if get(x, y - b, z) == Some(Mat::Skin) {
                            s.set(z, x, y - b, c);
                        }
                    }
                }
            }
        }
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
}
/// About two and a half heads: the 32 px figure.
pub const CHIBI: Build = Build { z: BODY_Z, xy: 1.0, shift: 1.0, detail: false };
/// About four and a half heads on the same head (Heph 2026-12-18: twice the height, less chibi, new detail).
pub const TALL: Build = Build { z: 1.95, xy: 1.32, shift: 2.2, detail: true };

/// The middle ground (Heph 2026-12-18): about three and a half heads, about 48 px.
pub const MID: Build = Build { z: 1.32, xy: 1.16, shift: 1.6, detail: true };

impl Build {
    /// Where the head's middle sits.
    fn head(&self) -> V3 {
        [0.0, 0.3, 20.0 * self.z + 7.2]
    }
}

pub fn smith_as(pose: &Pose, build: &Build) -> Figure {
    let head = [0.0, 0.3, 26.4];
    let hr = [5.2, 4.2, 4.6];
    let mut p = Vec::new();
    // the face's features first, so nothing swallows them: goggles on the brow
    for sx in [-1.0f32, 1.0] {
        p.push(ell([sx * 1.7, head[1] + 2.9, head[2] + 4.6], [1.0, 0.8, 0.85], Mat::Glass));
        p.push(ell([sx * 1.7, head[1] + 2.7, head[2] + 4.5], [1.35, 0.95, 1.15], Mat::Bronze));
    }
    // goggle strap round the head, above the ears
    p.push(Part {
        shape: Shape::And(Box::new(Shape::Ell(head, add(hr, [0.55, 0.55, 0.55]))), Box::new(Shape::Boxy([0.0, 0.0, head[2] + 4.4], [9.0, 9.0, 0.55], 0.0))),
        mat: Mat::Bronze,
    });
    // the tail: a bronze ring high at the back, then the hair rising and falling behind in a thick tapering lock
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
    // bangs: locks hanging over the brow, and longer ones down past the cheeks
    for (x, down, fwd) in [(-4.2f32, 3.2f32, 0.0f32), (-2.2, 1.6, 0.3), (0.0, 1.3, 0.4), (2.2, 1.7, 0.3), (4.2, 3.1, 0.0)] {
        let a = [x * 0.8, head[1] + 2.6, head[2] + 4.2];
        p.push(tube(a, [x, head[1] + 3.9 + fwd, head[2] + 4.2 - down], 1.1, 0.35, Mat::Hair));
    }
    for sx in [-1.0f32, 1.0] {
        p.push(tube([sx * 5.4, head[1] - 1.2, head[2] + 2.5], [sx * 5.6, head[1] - 0.8, head[2] - 4.4], 1.2, 0.45, Mat::Hair));
    }
    // the hair's mass: the head grown a little, up and back, with the face left open in front
    p.push(Part {
        shape: Shape::Cut(
            Box::new(Shape::Ell(add(head, [0.0, -0.5, 0.8]), add(hr, [1.0, 0.8, 0.6]))),
            Box::new(Shape::Boxy([0.0, head[1] + 4.0, head[2] - 2.0], [5.0, 3.0, 3.6], 1.2)),
        ),
        mat: Mat::Hair,
    });
    p.push(ell(head, hr, Mat::Skin));
    // the face: a flatter, wide front on the round head, so both eyes sit on it facing us; the chin small
    p.push(ell([0.0, head[1] + 1.6, head[2] - 1.0], [4.3, 2.9, 3.4], Mat::Skin));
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
    if build.detail {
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
    p.push(tube([0.0, 0.0, 19.8], [0.0, 0.2, 22.4], 1.2, 1.2, Mat::Skin));
    tag!(TORSO);
    // the hammer: an iron head lying on the ground at the right, long way across, bronze bands near its ends and a
    // gem in the face turned out; the haft up into the right hand
    let hh = [8.0, 3.2, 3.0];
    let hand = [5.4, 1.5, 12.0];
    let lhand = [-5.3, 1.1, 12.2];
    p.push(ell([hh[0], hh[1] + 2.85, hh[2] + 0.1], [1.0, 0.6, 1.0], Mat::Gem));
    for sx in [-1.0f32, 1.0] {
        p.push(boxy([hh[0] + sx * 2.5, hh[1], hh[2]], [0.5, 2.95, 2.95], 0.5, Mat::Bronze));
    }
    p.push(boxy(hh, [3.9, 2.6, 2.6], 0.8, Mat::Iron));
    tag!(TOOL);
    // gloves: big hands (the right one round the haft), bronze cuffs
    p.push(ell(hand, [1.65, 1.65, 1.6], Mat::Gloves));
    tag!(LOWER_R);
    p.push(ell(lhand, [1.6, 1.6, 1.55], Mat::Gloves));
    tag!(LOWER_L);
    p.push(tube([hh[0] - 0.8, hh[1] - 0.3, hh[2] + 2.0], add(hand, [-0.3, -0.2, 2.4]), 0.65, 0.6, Mat::Wood));
    p.push(ell(add(hand, [-0.35, -0.25, 2.8]), [0.75, 0.75, 0.6], Mat::Bronze));
    tag!(TOOL);
    for (sx, w, lower, upper) in [(1.0f32, hand, LOWER_R, UPPER_R), (-1.0, lhand, LOWER_L, UPPER_L)] {
        p.push(tube(add(w, [-sx * 0.2, -0.3, 1.2]), add(w, [-sx * 0.3, -0.4, 2.2]), 1.35, 1.3, Mat::Bronze));
        // the arm held a little out from the body: bare forearm, the sleeve rolled above the elbow, a puffed
        // shoulder
        let elbow = [sx * 4.8, 0.1, 15.6];
        p.push(tube(add(w, [-sx * 0.3, -0.4, 2.0]), elbow, 1.0, 1.1, Mat::Skin));
        tag!(lower);
        p.push(tube(elbow, add(elbow, [0.0, 0.0, 0.8]), 1.5, 1.5, Mat::Shirt));
        p.push(tube(add(elbow, [0.0, 0.0, 0.6]), [sx * 3.9, 0.0, 18.6], 1.2, 1.3, Mat::Shirt));
        p.push(ell([sx * 3.6, 0.0, 18.8], [1.7, 1.7, 1.5], Mat::Shirt));
        tag!(upper);
    }
    // charms on the belt at the left hip: two short bronze cords with a bead each
    for (k, dx) in [(0, -3.0f32), (1, -2.3)] {
        let top = [dx, 1.9, 12.0];
        let end = [dx - 0.2, 2.3, 9.6 - k as f32 * 0.9];
        p.push(ell(end, [0.6, 0.6, 0.7], if k == 0 { Mat::Gem } else { Mat::Bronze }));
        p.push(tube(top, end, 0.3, 0.3, Mat::Bronze));
    }
    tag!(PELVIS);
    // the apron: a narrow bib on the chest and a short skirt from the belt to above the knee, so the waist and the
    // legs show
    p.push(boxy([0.0, 2.2, 17.0], [1.9, 0.5, 1.5], 0.4, Mat::Apron));
    tag!(TORSO);
    p.push(boxy([0.0, 2.55, 10.9], [2.6, 0.5, 2.0], 0.4, Mat::Apron));
    // belt with a bronze buckle, round the waist
    p.push(boxy([0.0, 2.45, 12.8], [0.9, 0.4, 0.75], 0.2, Mat::Bronze));
    p.push(Part { shape: Shape::And(Box::new(Shape::Ell([0.0, 0.0, 12.8], [3.25, 2.4, 3.0])), Box::new(Shape::Boxy([0.0, 0.0, 12.8], [9.0, 9.0, 0.7], 0.0))), mat: Mat::Apron });
    tag!(PELVIS);
    // torso: chest, a narrow waist; then the hips
    p.push(ell([0.0, 0.0, 17.2], [3.2, 2.2, 2.4], Mat::Shirt));
    p.push(ell([0.0, 0.0, 14.6], [2.5, 1.9, 1.8], Mat::Shirt));
    tag!(TORSO);
    p.push(ell([0.0, 0.0, 11.9], [3.2, 2.2, 1.7], Mat::Trousers));
    tag!(PELVIS);
    // legs: apart, a little baggy at the knee, into the boots
    for (sx, thigh, shin, foot) in [(-1.0f32, THIGH_L, SHIN_L, FOOT_L), (1.0, THIGH_R, SHIN_R, FOOT_R)] {
        let hip = [sx * 1.7, 0.0, 11.6];
        let knee = [sx * 2.2, 0.4, 7.6];
        let ankle = [sx * 2.4, 0.0, 4.6];
        p.push(ell([sx * 2.4, 1.0, 1.3], [1.7, 2.6, 1.35], Mat::Boots));
        tag!(foot);
        // boots: a tall shaft with a bronze band at the top
        p.push(tube(ankle, add(ankle, [0.0, 0.0, 0.5]), 1.75, 1.75, Mat::Bronze));
        p.push(tube([sx * 2.4, 0.2, 1.4], ankle, 1.6, 1.65, Mat::Boots));
        p.push(tube(knee, add(ankle, [0.0, 0.0, 0.8]), 1.8, 1.45, Mat::Trousers));
        tag!(shin);
        p.push(tube(hip, knee, 1.6, 1.8, Mat::Trousers));
        tag!(thigh);
    }
    // chibi: the head a size up and set lower, the body shorter (about three heads in all)
    let new_head = build.head();
    let grow = 1.3;
    let squash = |v: V3| [v[0] * build.xy, v[1] * build.xy, v[2] * build.z];
    let pose = &Pose { shift: mul(pose.shift, build.shift), ..*pose };
    let mut pivots = [[0.0f32; 3]; BONES];
    pivots[PELVIS] = squash([0.0, 0.0, 11.9]);
    pivots[TORSO] = squash([0.0, 0.0, 13.0]);
    pivots[HEAD] = squash([0.0, 0.2, 20.0]);
    pivots[UPPER_R] = squash([3.6, 0.0, 18.8]);
    pivots[UPPER_L] = squash([-3.6, 0.0, 18.8]);
    pivots[LOWER_R] = squash([4.8, 0.1, 15.6]);
    pivots[LOWER_L] = squash([-4.8, 0.1, 15.6]);
    pivots[THIGH_R] = squash([1.7, 0.0, 11.6]);
    pivots[THIGH_L] = squash([-1.7, 0.0, 11.6]);
    pivots[SHIN_R] = squash([2.2, 0.4, 7.6]);
    pivots[SHIN_L] = squash([-2.2, 0.4, 7.6]);
    pivots[FOOT_R] = squash([2.4, 0.0, 4.6]);
    pivots[FOOT_L] = squash([-2.4, 0.0, 4.6]);
    pivots[TOOL] = squash(hand);
    let moves = bone_moves(pose, &pivots);
    let parts = p
        .into_iter()
        .zip(bones)
        .map(|(q, bone)| {
            let shape = if bone == HEAD {
                q.shape.map(&|v| add(new_head, mul(sub(v, head), grow)), [grow; 3])
            } else {
                q.shape.map(&squash, [build.xy, build.xy, build.z])
            };
            Part { shape: Shape::Moved(Box::new(shape), moves[bone].inverse()), mat: q.mat }
        })
        .collect();
    let face = mood_face([[34, 84, 74], [56, 138, 104], [128, 204, 156]], pose.mood);
    let face2 = anime_face2([[34, 84, 74], [56, 138, 104], [128, 204, 156]], [222, 120, 96]);
    Figure { parts, face, face2, head: moves[HEAD].apply(new_head), carry: moves[HEAD] }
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
/// Timid: quick little steps on tiptoe, hunched over the tool hugged to the chest, head down, eyes shut.
pub const TIMID: Bearing = Bearing { sway: 0.0, lean: -0.22, chin: -0.18, stride: 0.3, knee: 1.1, bounce: 1.0, tiptoe: 0.55, cross: 0.0, arms: 0.0, hip_hand: false, clutch: true, mood: Mood::Shut };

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
    let fig = Figure { parts: vec![ell([0.0, 0.0, c as f32 * 0.5], [r + 0.9, r, r * 0.95], Mat::Hair)], face: vec![], face2: vec![], head: [0.0, 0.0, -100.0], carry: Rigid::ID };
    fig.sheet(w, h, c)
}
