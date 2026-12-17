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
        }
    }
}

pub struct Part {
    pub shape: Shape,
    pub mat: Mat,
}

/// A figure: its parts (the first that holds a voxel colours it) and its face.
pub struct Figure {
    pub parts: Vec<Part>,
    /// The face, painted on the front of the head: (x, z) from the head's middle, colour.
    pub face: Vec<(i32, i32, [u8; 3])>,
    pub head: V3,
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
        let mut s = Sheet::new(w, h, count);
        let centre = |x: usize, y: usize, z: usize| [x as f32 + 0.5 - w as f32 * 0.5, y as f32 + 0.5 - h as f32 * 0.5, z as f32 + 0.5];
        // who holds each voxel
        let mut mat: Vec<Option<Mat>> = vec![None; w * h * count];
        let at = |x: usize, y: usize, z: usize| (z * h + y) * w + x;
        for z in 0..count {
            for y in 0..h {
                for x in 0..w {
                    let p = centre(x, y, z);
                    mat[at(x, y, z)] = self.parts.iter().find(|q| q.shape.d(p) <= 0.0).map(|q| q.mat);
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
                    let e = 0.5;
                    let n = unit([
                        self.field(add(p, [e, 0.0, 0.0])) - self.field(sub(p, [e, 0.0, 0.0])),
                        self.field(add(p, [0.0, e, 0.0])) - self.field(sub(p, [0.0, e, 0.0])),
                        self.field(add(p, [0.0, 0.0, e])) - self.field(sub(p, [0.0, 0.0, e])),
                    ]);
                    // trim: trimmed cloth at its edge across the cloth (not through it)
                    // (only along the hem and the top: a border all round makes a small piece all bronze)
                    let edge = m.trimmed() && [(0, 1), (0, -1)].iter().any(|&(a, c)| get(x + a, y, z + c) != Some(m));
                    let ramp = if edge { &BRONZE } else { m.ramp() };
                    // a little darker where something hangs over it (under the hair, under the apron's bib)
                    let over = (1..=2).any(|k| get(x, y, z + k).is_some_and(|o| o != m && o != Mat::Gem && (o == Mat::Hair || o == Mat::Apron)));
                    // a fill light from the camera's side, as in the old games' upper-left-front light: the sun can
                    // stand behind a figure that faces us, and a face must still read (skin most of all)
                    let fill = match m { Mat::Skin => 0.3, Mat::Hair => 0.12, _ => 0.1 } * (0.5 + 0.5 * n[1].max(0.0));
                    // where two materials meet, the edge is a band darker: the parts are told apart by soft inner
                    // lines, not black outlines
                    let seam = !edge && !matches!(m, Mat::Bronze | Mat::Gem | Mat::Glass)
                        && [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)].iter().any(|&(a, b, c)| get(x + a, y + b, z + c).is_some_and(|o| o != m && o != Mat::Gem));
                    let t = lit_std(n, LIGHT) + fill - if over { 0.12 } else { 0.0 } - if seam { 0.14 } else { 0.0 };
                    s.set_lit(z, x, y, ramp, n, t);
                }
            }
        }
        // the face: each of its px on the frontmost skin of the head there, and the px behind it (the camera looks
        // down on the face and sees both)
        let (hx, hz) = ((self.head[0] + w as f32 * 0.5).floor() as i32, self.head[2].floor() as i32);
        let back = (self.head[1] + h as f32 * 0.5) as i32;
        // The camera looks down at about 40 degrees, so slices are drawn squashed together (three slices to about
        // two rows of screen): a face drawn one px a slice loses rows. Each row of the face is drawn over one and a
        // half slices instead, alternately two and one, which comes back to about one screen row each.
        for &(u, v, c) in &self.face {
            let x = hx + u;
            let top = hz + FACE_UP + (v as f32 * 1.5).round() as i32;
            let bottom = hz + FACE_UP + ((v - 1) as f32 * 1.5).round() as i32 + 1;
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
pub fn smith() -> Figure {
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
    for k in 0..tail.len() - 1 {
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
    let head_parts = p.len();
    p.push(tube([0.0, 0.0, 19.8], [0.0, 0.2, 22.4], 1.2, 1.2, Mat::Skin));
    // the hammer: an iron head lying on the ground at the right, long way across, bronze bands near its ends and a
    // gem in the face turned out; the haft up into the right hand
    let hh = [8.0, 3.2, 3.0];
    p.push(ell([hh[0], hh[1] + 2.85, hh[2] + 0.1], [1.0, 0.6, 1.0], Mat::Gem));
    for sx in [-1.0f32, 1.0] {
        p.push(boxy([hh[0] + sx * 2.5, hh[1], hh[2]], [0.5, 2.95, 2.95], 0.5, Mat::Bronze));
    }
    p.push(boxy(hh, [3.9, 2.6, 2.6], 0.8, Mat::Iron));
    let hand = [5.4, 1.5, 12.0];
    let lhand = [-5.3, 1.1, 12.2];
    // gloves: big hands (the right one round the haft), bronze cuffs
    p.push(ell(hand, [1.65, 1.65, 1.6], Mat::Gloves));
    p.push(ell(lhand, [1.6, 1.6, 1.55], Mat::Gloves));
    p.push(tube([hh[0] - 0.8, hh[1] - 0.3, hh[2] + 2.0], add(hand, [-0.3, -0.2, 2.4]), 0.65, 0.6, Mat::Wood));
    p.push(ell(add(hand, [-0.35, -0.25, 2.8]), [0.75, 0.75, 0.6], Mat::Bronze));
    for (sx, w) in [(1.0f32, hand), (-1.0, lhand)] {
        p.push(tube(add(w, [-sx * 0.2, -0.3, 1.2]), add(w, [-sx * 0.3, -0.4, 2.2]), 1.35, 1.3, Mat::Bronze));
        // the arm held a little out from the body: bare forearm, the sleeve rolled above the elbow, a puffed
        // shoulder
        let elbow = [sx * 4.8, 0.1, 15.6];
        p.push(tube(add(w, [-sx * 0.3, -0.4, 2.0]), elbow, 1.0, 1.1, Mat::Skin));
        p.push(tube(elbow, add(elbow, [0.0, 0.0, 0.8]), 1.5, 1.5, Mat::Shirt));
        p.push(tube(add(elbow, [0.0, 0.0, 0.6]), [sx * 3.9, 0.0, 18.6], 1.2, 1.3, Mat::Shirt));
        p.push(ell([sx * 3.6, 0.0, 18.8], [1.7, 1.7, 1.5], Mat::Shirt));
    }
    // charms on the belt at the left hip: two short bronze cords with a bead each
    for (k, dx) in [(0, -3.0f32), (1, -2.3)] {
        let top = [dx, 1.9, 12.0];
        let end = [dx - 0.2, 2.3, 9.6 - k as f32 * 0.9];
        p.push(ell(end, [0.6, 0.6, 0.7], if k == 0 { Mat::Gem } else { Mat::Bronze }));
        p.push(tube(top, end, 0.3, 0.3, Mat::Bronze));
    }
    // the apron: a narrow bib on the chest and a short skirt from the belt to above the knee, so the waist and the
    // legs show
    p.push(boxy([0.0, 2.2, 17.0], [1.9, 0.5, 1.5], 0.4, Mat::Apron));
    p.push(boxy([0.0, 2.55, 10.9], [2.6, 0.5, 2.0], 0.4, Mat::Apron));
    // belt with a bronze buckle, round the waist
    p.push(boxy([0.0, 2.45, 12.8], [0.9, 0.4, 0.75], 0.2, Mat::Bronze));
    p.push(Part { shape: Shape::And(Box::new(Shape::Ell([0.0, 0.0, 12.8], [3.25, 2.4, 3.0])), Box::new(Shape::Boxy([0.0, 0.0, 12.8], [9.0, 9.0, 0.7], 0.0))), mat: Mat::Apron });
    // torso: chest, a narrow waist, hips
    p.push(ell([0.0, 0.0, 17.2], [3.2, 2.2, 2.4], Mat::Shirt));
    p.push(ell([0.0, 0.0, 14.6], [2.5, 1.9, 1.8], Mat::Shirt));
    p.push(ell([0.0, 0.0, 11.9], [3.2, 2.2, 1.7], Mat::Trousers));
    // legs: apart, a little baggy at the knee, into the boots
    for sx in [-1.0f32, 1.0] {
        let hip = [sx * 1.7, 0.0, 11.6];
        let knee = [sx * 2.2, 0.4, 7.6];
        let ankle = [sx * 2.4, 0.0, 4.6];
        // boots: a tall shaft with a bronze band at the top, a broad toe
        p.push(tube(ankle, add(ankle, [0.0, 0.0, 0.5]), 1.75, 1.75, Mat::Bronze));
        p.push(tube([sx * 2.4, 0.2, 1.4], ankle, 1.6, 1.65, Mat::Boots));
        p.push(ell([sx * 2.4, 1.0, 1.3], [1.7, 2.6, 1.35], Mat::Boots));
        p.push(tube(hip, knee, 1.6, 1.8, Mat::Trousers));
        p.push(tube(knee, add(ankle, [0.0, 0.0, 0.8]), 1.8, 1.45, Mat::Trousers));
    }
    // chibi: the head a size up and set lower, the body shorter (about three heads in all)
    let new_head = [0.0, 0.3, 24.0];
    let grow = 1.14;
    let p = p
        .into_iter()
        .enumerate()
        .map(|(i, q)| {
            let shape = if i < head_parts {
                q.shape.map(&|v| add(new_head, mul(sub(v, head), grow)), [grow; 3])
            } else {
                q.shape.map(&|v| [v[0], v[1], v[2] * 0.86], [1.0, 1.0, 0.86])
            };
            Part { shape, mat: q.mat }
        })
        .collect();
    let face = anime_face([[34, 84, 74], [56, 138, 104], [128, 204, 156]]);
    Figure { parts: p, face, head: new_head }
}
