//! The folk, rebuilt from first principles (Heph 2026-12-19: "rebuild the bodies and heads completely from
//! scratch ... start over from first principles and the guidance i provided").
//!
//! The guidance, in his words and from his reference sheet:
//! - proportions of the reference: about 3 heads tall, the head (with hair) about a third of the height and wider
//!   than the shoulders, arms hanging just off the body with the hands at the crotch, legs about a third;
//! - "widest is roughly correct dimensions" (the T candidate: about 54 px tall, 26 wide);
//! - not "rigid cylindrical legs and arms": the body is one smooth blended form, limbs taper and bulge;
//! - "a heart face": wide cheeks, a small pointed chin (a blunter jaw for men);
//! - no stamped faces: the face is 3D on the head; but the eyes are designed in screen px ("not square or
//!   triangular", "more whites", "at least a 2x2 iris") and painted onto the head where those px fall, so they
//!   turn with it;
//! - no shading next to an eye: the face is one flat tone (`Mat::Face`).
//!
//! Units are voxels (one screen px across). The skeleton and every pose are the game's own (people.rs).

use super::*;
use std::sync::Arc;

/// A face mark: px (screen dx, dy, colour) about a point of the head, posed into the world.
#[derive(Clone)]
pub struct Feat {
    pub at: V3,
    pub px: Vec<(i32, i32, [u8; 3])>,
    /// How far from `at` a painted voxel may be (so a mark hidden behind the head paints nothing).
    pub reach: f32,
}

/// The loft's distance (see Shape::Loft).
pub fn loft_d(secs: &[[f32; 5]], n: f32, p: V3) -> f32 {
    let (z0, zn) = (secs[0][0], secs[secs.len() - 1][0]);
    let zc = p[2].clamp(z0, zn);
    let i = (0..secs.len() - 1).find(|&i| zc <= secs[i + 1][0]).unwrap_or(secs.len() - 2);
    let (a, b) = (secs[i], secs[i + 1]);
    let t = ((zc - a[0]) / (b[0] - a[0]).max(1e-4)).clamp(0.0, 1.0);
    let p0 = if i > 0 { secs[i - 1] } else { a };
    let p3 = if i + 2 < secs.len() { secs[i + 2] } else { b };
    let cr = |c: usize| {
        let (q0, q1, q2, q3) = (p0[c], a[c], b[c], p3[c]);
        0.5 * (2.0 * q1 + (q2 - q0) * t + (2.0 * q0 - 5.0 * q1 + 4.0 * q2 - q3) * t * t + (3.0 * q1 - q0 - 3.0 * q2 + q3) * t * t * t)
    };
    let (cx, cy, rx, ry) = (cr(1), cr(2), cr(3).max(0.05), cr(4).max(0.05));
    let (dx, dy) = ((p[0] - cx).abs() / rx, (p[1] - cy).abs() / ry);
    let k = (dx.powf(n) + dy.powf(n)).powf(1.0 / n);
    let d2 = (k - 1.0) * rx.min(ry);
    let dz = (z0 - p[2]).max(p[2] - zn);
    if dz > 0.0 { (d2.max(0.0).powi(2) + dz * dz).sqrt() } else { d2.max(dz) }
}

/// Paint the marks: each px goes on the voxel the camera sees there (the preview's projection: a voxel at sheet
/// (x, y, z) shows at column x, row floor(y * 0.75) - z; the highest voxel wins), if it is skin near the mark.
pub fn paint(feats: &[Feat], s: &mut Sheet, get: &dyn Fn(i32, i32, i32) -> Option<Mat>, r: f32) {
    let (w, h, count) = (s.w as i32, s.h as i32, s.count as i32);
    let index = |v: V3| [(v[0] * r + w as f32 * 0.5).floor() as i32, (v[1] * r + h as f32 * 0.5).floor() as i32, (v[2] * r).floor() as i32];
    let row = |y: i32, z: i32| (y as f32 * 0.75).floor() as i32 - z;
    for f in feats {
        let a = index(f.at);
        let (col0, row0) = (a[0], row(a[1], a[2]));
        for &(dx, dy, c) in &f.px {
            let (x, want) = (col0 + dx, row0 + dy);
            // the highest voxel showing at this px, and of those the frontmost
            let mut seen = None;
            'z: for z in (0..count).rev() {
                for y in (0..h).rev() {
                    if row(y, z) == want && get(x, y, z).is_some() {
                        seen = Some((x, y, z));
                        break 'z;
                    }
                }
            }
            if let Some((x, y, z)) = seen {
                let d = len(sub([x as f32, y as f32, z as f32], [a[0] as f32, a[1] as f32, a[2] as f32]));
                if d <= f.reach * r && matches!(get(x, y, z), Some(Mat::Face | Mat::Skin)) {
                    s.set(z, x, y, c);
                }
            }
        }
    }
}

/// The folk's shading, as a place on the ramp (four tones: deep shade, shade, lit, highlight). A key light from
/// upper left and in front (where the camera is), so the side we see is mostly lit and every form turns to shade
/// on its right and underneath: clean bands, no speckle. Down one tone in creases (the space just out from the surface is partly
/// filled: armpits, between the legs, under the collar) and under what hangs over (fringe, chin, sleeves). A soft
/// bounce of light back up the shaded right edge so forms round off instead of going flat dark. Highlights only where
/// the light hits square on; hair gets a shine band round the crown.
pub fn tone(m: Mat, n: V3, filled: f32, above: i32, rest: V3, metal: bool) -> f32 {
    let light = unit([-0.62, 0.42, 0.66]);
    let key = crate::grow::dot(n, light);
    let mut t: f32 = if key > 0.85 { 0.8 } else if key > 0.3 { 0.6 } else if key > -0.3 { 0.4 } else { 0.3 };
    // bounce: a shaded surface facing right and a little down catches light off the ground
    if key <= 0.3 && n[0] > 0.55 && n[2] < 0.35 {
        t += 0.12;
    }
    if filled > 0.3 {
        t -= 0.25;
    }
    if above >= 3 && m != Mat::Hair {
        t -= 0.2;
    }
    if m == Mat::Hair {
        // the shine: a band across the upper head, broken by the strands
        let band = rest[2] > 0.0 && n[2] > 0.45 && n[2] < 0.8 && key > 0.3;
        if band {
            t = 0.8;
        }
    }
    // metal (Heph 2026-12-19: "Can the warrior's armor be a bit shinier?"): it shows what it reflects, not its
    // own light and shade. Up-facing parts mirror the bright sky, a dark band at the horizon (the classic chrome
    // line), the ground's softer bounce below; the key light adds a hot highlight where it reflects toward the
    // camera, and a white glint (1.0: past the ramp) at its very centre.
    if metal {
        let view = unit([0.0, 0.8, 0.6]);
        let half = unit(add(light, view));
        let spec = crate::grow::dot(n, half).max(0.0);
        // the reflected view ray's height says sky or ground
        let d = 2.0 * crate::grow::dot(n, view);
        let refl = sub(mul(n, d), view);
        t = if refl[2] > 0.45 { 0.7 } else if refl[2] > 0.05 { 0.5 } else if refl[2] > -0.3 { 0.15 } else { 0.4 };
        if key > 0.4 {
            t += 0.12;
        }
        if spec > 0.9 {
            t = 0.85;
        }
        if filled > 0.3 {
            t -= 0.25;
        }
        if spec > 0.975 && filled <= 0.3 {
            return 1.0;
        }
    }
    t.clamp(0.05, 0.95)
}

/// A metal glint.
pub const GLINT: [u8; 3] = [255, 255, 246];

/// How far `grounded` would drop this figure (its lowest filled slice in a w x h sheet), found by probing round
/// the feet only: cheap enough to run in the game (spring-chain roots each frame of a routine).
pub fn ground(fig: &Figure, w: usize, h: usize) -> f32 {
    let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
    for z in 0..40 {
        for foot in fig.feet {
            let (fx, fy) = ((foot[0] + cx).floor() as i32, (foot[1] + cy).floor() as i32);
            for x in fx - 5..=fx + 5 {
                for y in fy - 6..=fy + 6 {
                    let p = [x as f32 + 0.5 - cx, y as f32 + 0.5 - cy, z as f32 + 0.5];
                    if fig.parts.iter().any(|q| q.shape.d(p) <= 0.0) {
                        return z as f32;
                    }
                }
            }
        }
    }
    0.0
}

fn mirror(v: V3) -> V3 {
    [-v[0], v[1], v[2]]
}
fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// Who: a woman or a man, and what they wear.
#[derive(Clone, Copy, PartialEq)]
pub enum Kit {
    Monk,
    WhiteMage,
    Bard,
    Fighter,
    BlackMage,
    RedMage,
}

/// Which of the rebuilt folk wears this look (None: not rebuilt yet; the old body is used).
pub fn kit_of(look: &Look) -> Option<Kit> {
    match (look.outfit, look.tool, look.hat) {
        (Outfit::Silk, ..) => Some(Kit::Monk),
        (Outfit::Miko, ..) => Some(Kit::WhiteMage),
        (Outfit::Jaunty, ..) => Some(Kit::Bard),
        (Outfit::Plate, Tool::Sword, _) => Some(Kit::Fighter),
        (Outfit::Plate, Tool::Tower, _) => Some(Kit::RedMage),
        (Outfit::Robe, _, Hat::Witch) => Some(Kit::BlackMage),
        _ => None,
    }
}

/// The Fighter in gold plate (Heph 2026-12-19: "Add the warrior to my preview set so I can check silver vs gold").
pub const FIGHTER_GOLD: Look = Look { pal: Pal { metal: GOLD, boots: GOLD, trim: STEEL, ..FIGHTER.pal }, ..FIGHTER };

/// The heart head: sections (z, cx, cy, rx, ry), wide at the cheekbones, tapering to a small chin.
fn head_secs(male: bool) -> Vec<[f32; 5]> {
    if male {
        vec![
            [32.4, 0.0, 1.3, 1.4, 1.0],
            [33.2, 0.0, 1.0, 3.0, 2.2],
            [34.6, 0.0, 0.6, 5.0, 3.3],
            [36.3, 0.0, 0.3, 6.4, 4.0],
            [38.2, 0.0, 0.1, 6.9, 4.4],
            [40.6, 0.0, 0.0, 7.0, 4.7],
            [43.2, 0.0, -0.2, 6.6, 4.7],
            [45.4, 0.0, -0.4, 5.0, 3.9],
            [46.8, 0.0, -0.5, 2.6, 2.2],
            [47.3, 0.0, -0.5, 0.6, 0.6],
        ]
    } else {
        vec![
            [32.6, 0.0, 1.4, 0.7, 0.7],
            [33.4, 0.0, 1.1, 2.1, 1.8],
            [34.8, 0.0, 0.7, 4.3, 3.0],
            [36.4, 0.0, 0.3, 6.2, 3.9],
            [38.2, 0.0, 0.1, 7.0, 4.4],
            [40.6, 0.0, 0.0, 7.1, 4.7],
            [43.2, 0.0, -0.2, 6.7, 4.7],
            [45.4, 0.0, -0.4, 5.1, 3.9],
            [46.8, 0.0, -0.5, 2.6, 2.2],
            [47.3, 0.0, -0.5, 0.6, 0.6],
        ]
    }
}
fn inflate(secs: &[[f32; 5]], dr: f32, top: f32) -> Vec<[f32; 5]> {
    let n = secs.len();
    secs.iter().enumerate().map(|(i, q)| [q[0] + if i == n - 1 { top } else if i == n - 2 { top * 0.7 } else { 0.0 }, q[1], q[2], q[3] + dr, q[4] + dr]).collect()
}

/// The eyes, mouth and (for men) brows, designed in screen px. Left eye (screen left, u -4..-2 about the head's
/// middle), the right one its mirror (u' = -1 - u): a soft dark top two wide, a 2x2 iris (its dark at the top),
/// a white on the outer side of both iris rows; the outer-upper corner left as skin, so the eye reads round, not
/// square or triangular.
fn eyes(iris: [[u8; 3]; 3], skin: Ramp, hair: Ramp, male: bool) -> (Vec<(i32, i32, [u8; 3])>, Vec<(i32, i32, [u8; 3])>) {
    let top = mix(iris[0], [24, 16, 28], 0.45);
    let soft = mix(top, skin[2], 0.55);
    let white = [238, 242, 252];
    let mut left = vec![(-1, 0, soft), (0, 0, top), (1, 0, top), (-1, 1, white), (0, 1, iris[0]), (1, 1, iris[1]), (-1, 2, white), (0, 2, iris[1]), (1, 2, iris[2])];
    // a taller eye (env FOLK_EYE=3; Heph 2026-12-19: "widen eyes vertically by 1px, be prepared to revert"): the
    // iris three rows, its light at the bottom, the white beside all three
    if std::env::var("FOLK_EYE").as_deref() == Ok("3") {
        left = vec![(-1, 0, soft), (0, 0, top), (1, 0, top), (-1, 1, white), (0, 1, iris[0]), (1, 1, iris[1]), (-1, 2, white), (0, 2, iris[1]), (1, 2, iris[1]), (-1, 3, white), (0, 3, iris[1]), (1, 3, iris[2])];
    }
    if male {
        let brow = mix(hair[0], skin[1], 0.25);
        left.extend([(-1, -2, brow), (0, -2, brow), (1, -2, brow)]);
    }
    let right = left.iter().map(|&(u, v, c)| (-u, v, c)).collect();
    (left, right)
}

/// The legs solved fresh (Heph 2026-12-19: legs swayed "side to side wrong but together", then a fix made the
/// standing stances "extremely bowlegged": "actually recompute fresh"). The pose says where each ankle goes; the
/// leg is then rebuilt to reach it with the knee hinging straight forward, so hip, knee and ankle stay in one line
/// seen from the front (never bowed out or knocked in), and the foot keeps the angle to the ground the pose gave it.
/// Where the ankle goes: as posed in height and forward, but sideways where the thigh's own spread carries a straight
/// leg, with the hips' sway taken out (pelvis not shifted or rolled, the legs' shared spread removed), so feet stay
/// planted as the hips sway.
fn legs(pose: &Pose, piv: &[V3; BONES]) -> Pose {
    let yaw = pose.turn[PELVIS][2];
    let side = [yaw.cos(), yaw.sin(), 0.0];
    let ankle = |p: &Pose, foot: usize| bone_moves(p, piv)[foot].apply(piv[foot]);
    let mut calm = *pose;
    calm.shift[0] = 0.0;
    calm.shift[1] = 0.0;
    calm.turn[PELVIS][1] = 0.0;
    let mean = (pose.turn[THIGH_L][1] + pose.turn[THIGH_R][1]) * 0.5;
    calm.turn[THIGH_L][1] -= mean;
    calm.turn[THIGH_R][1] -= mean;
    // the width comes from the thigh's spread carried straight down (the old poses pulled each shin back in under
    // the body, which with a bent knee reads bowlegged): the foot lands on the line of the thigh, never inside it
    for sn in [SHIN_L, SHIN_R] {
        calm.turn[sn] = [0.0; 3];
    }
    for th in [THIGH_L, THIGH_R] {
        calm.turn[th][0] = 0.0;
    }
    let mut out = *pose;
    // a leg whose ankle is well above the other's is kicking or tucked, not standing: it is left as posed (Heph
    // 2026-12-20 on the Monk: "a mess of random bending overs"; solving a kick for a planted foot bent it all wrong)
    let low = ankle(pose, FOOT_L)[2].min(ankle(pose, FOOT_R)[2]);
    for (th, sn, ft) in [(THIGH_L, SHIN_L, FOOT_L), (THIGH_R, SHIN_R, FOOT_R)] {
        let posed = ankle(pose, ft);
        let free = ((posed[2] - low - 3.0) / 3.0).clamp(0.0, 1.0);
        // how much of the thigh's spread the foot follows (1: all of it, a straight leg)
        let follow: f32 = std::env::var("FOLK_WIDE").ok().and_then(|v| v.parse().ok()).unwrap_or(0.5);
        let hip_at = crate::grow::dot(bone_moves(&calm, piv)[th].apply(piv[th]), side);
        let foot_at = hip_at + (crate::grow::dot(ankle(&calm, ft), side) - hip_at - crate::grow::dot(sub(piv[ft], piv[th]), [1.0, 0.0, 0.0])) * follow + crate::grow::dot(sub(piv[ft], piv[th]), [1.0, 0.0, 0.0]);
        let lateral = foot_at - crate::grow::dot(posed, side);
        let want = add(posed, mul(side, lateral));
        // unknowns: thigh pitch, thigh spread, knee bend; the shin never spreads (the knee is a hinge)
        let get = |p: &Pose| [p.turn[th][0], p.turn[th][1], p.turn[sn][0]];
        let set = |p: &mut Pose, q: [f32; 3]| {
            p.turn[th][0] = q[0];
            p.turn[th][1] = q[1];
            p.turn[sn][0] = q[2].min(0.0);
        };
        out.turn[sn][1] = 0.0;
        let mut q = get(&out);
        for _ in 0..10 {
            set(&mut out, q);
            let r = sub(ankle(&out, ft), want);
            if len(r) < 0.02 {
                break;
            }
            let mut jac = [[0.0f32; 3]; 3];
            for j in 0..3 {
                let mut qq = q;
                qq[j] += 0.01;
                let mut pp = out;
                set(&mut pp, qq);
                let d = sub(ankle(&pp, ft), ankle(&out, ft));
                for i in 0..3 {
                    jac[i][j] = d[i] / 0.01;
                }
            }
            // damped least squares: (J^T J + l I) dq = -J^T r
            let mut a = [[0.0f32; 3]; 3];
            let mut g = [0.0f32; 3];
            for i in 0..3 {
                for j in 0..3 {
                    a[i][j] = (0..3).map(|k| jac[k][i] * jac[k][j]).sum::<f32>() + if i == j { 0.5 } else { 0.0 };
                }
                g[i] = -(0..3).map(|k| jac[k][i] * r[k]).sum::<f32>();
            }
            let det = |m: [[f32; 3]; 3]| m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
            let da = det(a);
            if da.abs() < 1e-6 {
                break;
            }
            for j in 0..3 {
                let mut m = a;
                for i in 0..3 {
                    m[i][j] = g[i];
                }
                q[j] += (det(m) / da).clamp(-0.4, 0.4);
            }
            q[2] = q[2].min(0.0);
        }
        let qp = get(pose);
        let q = [0, 1, 2].map(|j| q[j] + (qp[j] - q[j]) * free);
        set(&mut out, q);
        out.turn[sn][1] = pose.turn[sn][1] * free;
        // the foot keeps the angle the pose gave it
        out.turn[ft][0] = pose.turn[ft][0] + (pose.turn[th][0] + pose.turn[sn][0]) - (out.turn[th][0] + out.turn[sn][0]);
        out.turn[ft][1] = pose.turn[ft][1] + (pose.turn[th][1] + pose.turn[sn][1]) - out.turn[th][1];
        // The poses meant their foot yaw as turn-out, but a + yaw carries the toe toward -x, so on the right foot
        // it turned the toes IN: pigeon toes under bent knees, the bowlegged look. Turn-out is outward here.
        out.turn[ft][2] = -pose.turn[ft][2];
    }
    out
}

/// A figure of the rebuilt folk in `pose`.
pub fn folk(kit: Kit, pose: &Pose) -> Figure {
    let look = match kit {
        Kit::Monk => MONK,
        Kit::WhiteMage => WHITE_MAGE,
        Kit::Bard => BARD,
        Kit::Fighter => FIGHTER,
        Kit::BlackMage => BLACK_MAGE,
        Kit::RedMage => RED_MAGE,
    };
    folk_as(kit, &look, pose)
}

/// The same in a given look (its palette: a gold Fighter, say).
pub fn folk_as(kit: Kit, look: &Look, pose: &Pose) -> Figure {
    let look = *look;
    let male = matches!(kit, Kit::Bard | Kit::Fighter | Kit::BlackMage);
    let m = |f: f32, v: f32| if male { v } else { f };
    // the skeleton at rest
    let sh = m(5.0, 5.7);
    let mut piv = [[0.0f32; 3]; BONES];
    piv[PELVIS] = [0.0, 0.0, 19.5];
    piv[TORSO] = [0.0, 0.0, 22.0];
    piv[CHEST] = [0.0, 0.0, 26.0];
    piv[HEAD] = [0.0, 0.3, 32.6];
    piv[UPPER_R] = [sh, 0.0, 30.0];
    piv[LOWER_R] = [sh + 0.6, -0.2, 24.6];
    piv[THIGH_R] = [m(2.5, 2.4), 0.0, 18.6];
    piv[SHIN_R] = [m(2.6, 2.5), 0.3, 10.4];
    piv[FOOT_R] = [m(2.65, 2.55), -0.1, 2.3];
    // (hip, knee and ankle in one straight line: Heph 2026-12-19 found the legs knock-kneed, then bowlegged)
    piv[TOOL] = [sh + 1.0, 0.5, 18.6];
    for (l, r) in [(UPPER_L, UPPER_R), (LOWER_L, LOWER_R), (THIGH_L, THIGH_R), (SHIN_L, SHIN_R), (FOOT_L, FOOT_R)] {
        piv[l] = mirror(piv[r]);
    }
    // the whole figure is modelled at about 48 px and then scaled to the reference size (env FOLK_XY, FOLK_Y, FOLK_Z); deeper front to back than across (Heph 2026-12-19: "Theyre too thin front-to-back!")
    let ev = |k: &str, v: f32| std::env::var(k).ok().and_then(|x| x.parse().ok()).unwrap_or(v);
    let kk = [ev("FOLK_XY", 1.38), ev("FOLK_Y", 2.0), ev("FOLK_Z", 1.12)];
    let scale = move |v: V3| [v[0] * kk[0], v[1] * kk[1], v[2] * kk[2]];
    let sc = move |s: &Shape| s.map(&scale, kk);
    for v in piv.iter_mut() {
        *v = scale(*v);
    }
    // the head leans back toward the camera (it looks down at about 40 degrees; 0.45 halved, Heph 2026-12-19): the face gains rows and the
    // crown of the hair, which otherwise fills the head, loses them (env FOLK_TILT)
    // Heph 2026-12-19: "a clamped delta hack to the neck bend based on the dot product of head facing to camera
    // direction": full lean when the face points at the camera, none from the side or behind
    // Feet stay planted while the hips sway (Heph 2026-12-19: "The legs still sway side to side wrong but
    // together"): the walk carries the hips sideways and rolls them, and both legs followed. Each thigh's spread is
    // solved so its ankle keeps the sideways place it has with no sway (pelvis not shifted or rolled, and the
    // legs' shared spread taken out; each leg's own spread, such as a crossing step, is kept).
    let solved;
    let pose = if pose.exact { pose } else { solved = legs(pose, &piv); &solved };
    let facing = mv(&bone_moves(pose, &piv)[HEAD].m, [0.0, 1.0, 0.0]);
    let toward = facing[1] / (facing[0] * facing[0] + facing[1] * facing[1]).sqrt().max(1e-4);
    let mut pose = *pose;
    pose.turn[HEAD][0] += ev("FOLK_TILT", 0.225) * toward.clamp(0.0, 1.0);
    let mut moves = bone_moves(&pose, &piv);
    if pose.tool_on == TORSO {
        // slung: on the folk the old SLUNG turn about the hand swung the tool round in front; carry it across the
        // back instead, from the right shoulder down to the left hip, whatever it is
        let r = rot([0.0, -0.75, std::f32::consts::PI]);
        let back = scale([0.0, -4.4, 26.0]);
        let local = Rigid { m: r, t: sub(back, mv(&r, piv[TOOL])) };
        moves[TOOL] = moves[CHEST].then(&local);
    }
    let mv = |s: Shape, b: usize| Shape::Moved(Box::new(sc(&s)), moves[b].inverse());
    // the rest pivots as modelled (the pieces below are written in these numbers)
    let piv0 = piv.map(|v| [v[0] / kk[0], v[1] / kk[1], v[2] / kk[2]]);

    // ---- the body: one smooth form, piece by piece (bone, shape at rest)
    let mut pieces: Vec<(usize, Shape)> = vec![];
    let loft = |v: Vec<[f32; 5]>, n: f32| Shape::Loft(v, n);
    // hips and seat
    pieces.push((PELVIS, loft(vec![[16.4, 0.0, -0.1, m(4.3, 3.9), m(2.9, 2.7)], [18.6, 0.0, -0.2, m(4.9, 4.2), m(3.2, 2.9)], [20.6, 0.0, 0.0, m(4.4, 4.1), m(2.9, 2.8)], [22.0, 0.0, 0.0, m(3.8, 4.0), m(2.6, 2.7)]], 2.3)));
    // waist
    pieces.push((TORSO, loft(vec![[21.4, 0.0, 0.0, m(3.9, 4.1), m(2.6, 2.7)], [23.8, 0.0, 0.1, m(3.5, 4.1), m(2.4, 2.7)], [26.0, 0.0, 0.1, m(3.9, 4.6), m(2.6, 2.9)]], 2.3)));
    // chest, wide and soft at the shoulders
    pieces.push((CHEST, loft(vec![[25.4, 0.0, 0.1, m(3.9, 4.6), m(2.6, 2.9)], [27.6, 0.0, 0.2, m(4.5, 5.3), m(3.0, 3.3)], [29.6, 0.0, 0.0, m(4.8, 5.7), m(2.9, 3.1)], [30.8, 0.0, -0.1, m(4.4, 5.3), m(2.4, 2.6)], [31.6, 0.0, -0.1, m(2.4, 2.8), m(1.8, 2.0)]], 2.4)));
    if !male {
        for sx in [-1.0, 1.0] {
            pieces.push((CHEST, Shape::Ell([sx * 1.9, 1.5, 27.6], [1.8, 1.5, 1.5])));
        }
    }
    for (up, lo, sx) in [(UPPER_R, LOWER_R, 1.0f32), (UPPER_L, LOWER_L, -1.0)] {
        let s = piv0[up];
        let e = piv0[lo];
        let wr = [sx * (sh + 0.9), 0.3, 19.8];
        // shoulder cap, upper arm tapering to the elbow with a soft biceps
        pieces.push((CHEST, Shape::Ell([sx * (sh - 0.4), 0.0, 30.0], [m(1.9, 2.2), 1.8, 1.6])));
        pieces.push((up, Shape::Tube(s, e, m(1.6, 1.85), m(1.2, 1.4))));
        pieces.push((up, Shape::Ell([sx * (sh + 0.3), 0.3, 27.3], [m(1.4, 1.7), m(1.4, 1.6), 2.2])));
        // forearm full under the elbow, slim wrist, a small hand
        pieces.push((lo, Shape::Tube(e, wr, m(1.25, 1.45), m(0.85, 1.0))));
        pieces.push((lo, Shape::Ell([sx * (sh + 0.7), 0.1, 22.9], [m(1.3, 1.55), m(1.3, 1.5), 1.8])));
        pieces.push((lo, Shape::Ell([sx * (sh + 1.0), 0.5, 18.6], [m(1.0, 1.15), m(1.3, 1.4), m(1.5, 1.6)])));
    }
    for (th, sn, ft, sx) in [(THIGH_R, SHIN_R, FOOT_R, 1.0f32), (THIGH_L, SHIN_L, FOOT_L, -1.0)] {
        let (hp, kn, an) = (piv0[th], piv0[sn], piv0[ft]);
        // thigh full at the hip, tapering to the knee, its mass at the front
        pieces.push((th, Shape::Tube(hp, kn, m(2.25, 2.2), m(1.6, 1.7))));
        pieces.push((th, Shape::Ell([sx * (hp[0].abs() + 0.45), 0.5, 15.0], [m(2.0, 1.9), 2.2, 3.4])));
        // shin with a calf at the back, slim ankle
        pieces.push((sn, Shape::Tube(kn, an, m(1.55, 1.7), m(0.95, 1.05))));
        pieces.push((sn, Shape::Ell([sx * (kn[0].abs() + 0.05), -0.5, 7.6], [m(1.5, 1.7), 1.6, 2.5])));
        // small feet
        pieces.push((ft, Shape::Ell([sx * an[0].abs(), 1.0, 1.0], [m(1.2, 1.35), m(2.2, 2.5), 1.05])));
    }
    // the neck
    pieces.push((CHEST, Shape::Tube([0.0, 0.0, 30.6], [0.0, 0.4, 34.0], m(1.4, 1.7), m(1.35, 1.6))));

    // ---- clothes: which material each body piece wears, and where (regions in the piece's rest place)
    let body = Arc::new(pieces.iter().map(|(b, s)| mv(s.clone_shape(), *b)).collect::<Vec<_>>());
    let below = |z: f32| Shape::Boxy([0.0, 0.0, z - 50.0], [60.0, 60.0, 50.0], 0.0);
    let above = |z: f32| Shape::Boxy([0.0, 0.0, z + 50.0], [60.0, 60.0, 50.0], 0.0);
    let mut parts: Vec<Part> = vec![];
    let mut shells: Vec<Part> = vec![];
    // what each piece wears: a list of (region, material), the first that holds the point; None = everywhere
    let wear = |i: usize, b: usize, z_mid: f32| -> Vec<(Option<Shape>, Mat)> {
        let arm = matches!(b, UPPER_R | UPPER_L | LOWER_R | LOWER_L);
        let hand = matches!(b, LOWER_R | LOWER_L) && z_mid < 19.5;
        let leg = matches!(b, THIGH_R | THIGH_L | SHIN_R | SHIN_L);
        let foot = matches!(b, FOOT_R | FOOT_L);
        let neck = i == pieces.len() - 1;
        let _ = i;
        match kit {
            // saffron crop top, bare midriff and arms, a pink sash at the hips, baggy pink trousers, slippers
            Kit::Monk => match b {
                CHEST if neck => vec![(None, Mat::Skin)],
                CHEST => vec![(Some(Shape::And(Box::new(above(26.2)), Box::new(Shape::Boxy([0.0, 0.0, 28.0], [4.6, 9.0, 4.0], 1.0)))), Mat::Shirt), (None, Mat::Skin)],
                TORSO => vec![(Some(below(22.6)), Mat::Apron), (None, Mat::Skin)],
                PELVIS => vec![(Some(above(20.6)), Mat::Apron), (None, Mat::Trousers)],
                _ if leg => vec![(None, Mat::Trousers)],
                _ if foot => vec![(None, Mat::Boots)],
                _ => vec![(None, Mat::Skin)],
            },
            // white top with wide sleeves, red hakama (a shell), white socks
            Kit::WhiteMage => match b {
                CHEST if neck => vec![(Some(below(31.2)), Mat::Shirt), (None, Mat::Skin)],
                CHEST | TORSO | PELVIS => vec![(None, Mat::Shirt)],
                _ if hand => vec![(None, Mat::Skin)],
                _ if arm => vec![(None, Mat::Shirt)],
                _ if leg => vec![(None, Mat::Trousers)],
                _ if foot => vec![(None, Mat::Boots)],
                _ => vec![(None, Mat::Skin)],
            },
            // rose shirt, a green vest open down the front, cream trousers into tall boots
            Kit::Bard => match b {
                CHEST if neck => vec![(Some(below(31.0)), Mat::Shirt), (None, Mat::Skin)],
                CHEST | TORSO => vec![(Some(Shape::Cut(Box::new(above(20.0)), Box::new(Shape::Boxy([0.0, 4.0, 26.0], [1.1, 2.5, 8.0], 0.4)))), Mat::Apron), (None, Mat::Shirt)],
                PELVIS => vec![(Some(above(20.8)), Mat::Apron), (None, Mat::Trousers)],
                _ if hand => vec![(None, Mat::Skin)],
                _ if arm => vec![(None, Mat::Shirt)],
                SHIN_R | SHIN_L => vec![(Some(below(8.4)), Mat::Boots), (None, Mat::Trousers)],
                _ if leg => vec![(None, Mat::Trousers)],
                _ if foot => vec![(None, Mat::Boots)],
                _ => vec![(None, Mat::Skin)],
            },
            // a long black robe with wide sleeves (the robe's skirt is a shell)
            Kit::BlackMage => match b {
                CHEST if neck => vec![(Some(below(31.4)), Mat::Shirt), (None, Mat::Skin)],
                _ if hand => vec![(None, Mat::Skin)],
                _ if foot => vec![(None, Mat::Boots)],
                _ => vec![(None, Mat::Shirt)],
            },
            // red plate over a cream shirt: cuirass, gold belt, red skirts of the legs, red vambraces and greaves
            Kit::RedMage => match b {
                CHEST if neck => vec![(Some(below(31.0)), Mat::Shirt), (None, Mat::Skin)],
                CHEST => vec![(None, Mat::Iron)],
                TORSO => vec![(Some(above(22.2)), Mat::Iron), (None, Mat::Bronze)],
                PELVIS => vec![(Some(above(20.6)), Mat::Bronze), (None, Mat::Trousers)],
                _ if hand => vec![(None, Mat::Gloves)],
                LOWER_R | LOWER_L => vec![(Some(below(23.4)), Mat::Boots), (None, Mat::Shirt)],
                _ if arm => vec![(None, Mat::Shirt)],
                SHIN_R | SHIN_L => vec![(None, Mat::Boots)],
                _ if leg => vec![(None, Mat::Trousers)],
                _ if foot => vec![(None, Mat::Boots)],
                _ => vec![(None, Mat::Skin)],
            },
            // steel breastplate over navy, navy sleeves and trousers, steel greaves and gauntlets
            Kit::Fighter => match b {
                CHEST if neck => vec![(Some(below(31.0)), Mat::Shirt), (None, Mat::Skin)],
                CHEST => vec![(None, Mat::Iron)],
                TORSO => vec![(Some(above(22.2)), Mat::Iron), (None, Mat::Bronze)],
                PELVIS => vec![(Some(above(20.6)), Mat::Bronze), (None, Mat::Trousers)],
                _ if hand => vec![(None, Mat::Gloves)],
                LOWER_R | LOWER_L => vec![(Some(below(23.0)), Mat::Boots), (None, Mat::Shirt)],
                _ if arm => vec![(None, Mat::Shirt)],
                SHIN_R | SHIN_L => vec![(None, Mat::Boots)],
                _ if leg => vec![(None, Mat::Trousers)],
                _ if foot => vec![(None, Mat::Boots)],
                _ => vec![(None, Mat::Skin)],
            },
        }
    };
    for (i, (b, s)) in pieces.iter().enumerate() {
        for (region, mat) in wear(i, *b, s.middle()[2]) {
            parts.push(Part { shape: Shape::Group(body.clone(), 0.7, i, region.map(|r| Box::new(sc(&r)))), mat });
        }
    }

    // ---- the head: separate from the body, so the chin stays a chin
    let hs = head_secs(male);
    let head = Shape::Loft(hs.clone(), 2.4);
    let front = Shape::Boxy([0.0, 5.0, 36.0], [6.0, 4.0, 5.2], 0.0);
    let head_parts = vec![
        Part { shape: mv(Shape::And(Box::new(head.clone_shape()), Box::new(front)), HEAD), mat: Mat::Face },
        Part { shape: mv(head.clone_shape(), HEAD), mat: Mat::Skin },
    ];

    // ---- hair: a shell over the head with the face cut out of it (a centre part in the fringe for her), and the
    // style's own locks
    let brow = m(40.8, 41.4);
    let mut window = vec![Shape::Boxy([0.0, 6.0, brow - 5.0], [m(5.0, 5.4), 4.5, 5.0], 1.4)];
    if !male {
        window.push(Shape::Ell([0.0, 6.0, brow + 0.2], [1.2, 4.5, 1.2]));
    }
    let shell = |dr: f32, top: f32, floor: f32| Shape::Cut(Box::new(Shape::Cut(Box::new(Shape::Loft(inflate(&hs, dr, top), 2.4)), Box::new(Shape::Or(window.iter().map(|w| w.clone_shape()).collect())))), Box::new(below(floor)));
    let mut hair: Vec<Shape> = vec![];
    let mut ribbon: Vec<Shape> = vec![];
    match kit {
        Kit::Monk => {
            hair.push(shell(1.1, 0.8, 35.5));
            for sx in [-1.0f32, 1.0] {
                // side locks past the cheeks
                hair.push(Shape::Tube([sx * 6.6, 2.0, 40.0], [sx * 6.0, 2.6, 34.2], 1.5, 1.0));
                // a knot high on each side of the crown, a ribbon bow on it, a braid hanging behind
                hair.push(Shape::Ell([sx * 5.6, -1.2, 45.6], [2.0, 2.0, 2.0]));
                ribbon.push(Shape::Ell([sx * 6.8, -1.6, 44.4], [1.4, 0.9, 0.9]));
                // (the game hangs the braids as spring chains when the pose leaves its tails off)
                for k in 0..if pose.tail { 7 } else { 1 } {
                    let t = k as f32;
                    hair.push(Shape::Ell([sx * (7.4 + t * 0.25), -2.2 - t * 0.15, 42.6 - t * 2.6], [1.3 - t * 0.07, 1.2, 1.5]));
                }
            }
        }
        Kit::WhiteMage => {
            hair.push(shell(1.1, 0.8, 34.6));
            for sx in [-1.0f32, 1.0] {
                hair.push(Shape::Tube([sx * 6.7, 2.0, 40.0], [sx * 6.1, 2.6, 32.8], 1.6, 1.1));
                // low braids from behind the ears, over the front of the shoulders
                for k in 0..if pose.tail { 6 } else { 1 } {
                    let t = k as f32;
                    hair.push(Shape::Ell([sx * (5.4 + t * 0.15), 0.6 + t * 0.35, 34.4 - t * 2.3], [1.3 - t * 0.06, 1.2, 1.4]));
                }
                if pose.tail {
                    ribbon.push(Shape::Ell([sx * 6.3, 2.7, 20.6], [1.1, 0.9, 0.7]));
                }
            }
        }
        Kit::Bard => {
            hair.push(shell(1.3, 1.2, 36.2));
            // soft fluffy lumps round the crown and over the ears
            for (x, y, z, r) in [(0.0, 1.0, 47.6, 2.4), (-3.6, 0.6, 46.8, 2.2), (3.6, 0.6, 46.8, 2.2), (-6.4, 0.4, 43.4, 2.0), (6.4, 0.4, 43.4, 2.0), (-7.0, 0.8, 39.6, 1.6), (7.0, 0.8, 39.6, 1.6), (0.0, -4.2, 43.0, 2.6), (-1.6, 3.6, 43.6, 1.6), (1.8, 3.6, 43.8, 1.5)] {
                hair.push(Shape::Ell([x, y, z], [r, r, r * 0.9]));
            }
        }
        Kit::BlackMage => {
            // long straight purple hair under the hat: down past the shoulders behind (spring chains in the game)
            hair.push(shell(1.1, 0.6, 35.0));
            for sx in [-1.0f32, 1.0] {
                hair.push(Shape::Tube([sx * 6.7, 1.8, 40.0], [sx * 6.2, 2.2, 33.0], 1.6, 1.1));
            }
            if pose.tail {
                hair.push(Shape::Loft(vec![[27.0, 0.0, -3.6, 4.6, 1.4], [33.0, 0.0, -4.4, 5.8, 1.8], [40.0, 0.0, -4.6, 6.6, 2.0]], 2.6));
            }
        }
        Kit::RedMage => {
            // shoulder-length brown hair under the crested helm
            hair.push(shell(1.0, 0.6, 33.2));
            for sx in [-1.0f32, 1.0] {
                hair.push(Shape::Tube([sx * 6.6, 1.6, 40.0], [sx * 6.2, 1.8, 32.6], 1.5, 1.2));
            }
        }
        Kit::Fighter => {
            hair.push(shell(0.9, 0.6, 37.6));
            // short spikes swept up and back
            for (x, y, z, dx, dy, dz) in [(0.0, 1.5, 46.5, 0.0, -0.5, 3.0), (-3.0, 1.0, 46.0, -1.2, -0.8, 2.4), (3.0, 1.0, 46.0, 1.2, -0.8, 2.4), (-5.4, 0.0, 44.2, -2.0, -0.6, 1.4), (5.4, 0.0, 44.2, 2.0, -0.6, 1.4), (0.0, -3.0, 45.6, 0.0, -2.0, 1.6), (-1.8, 4.2, 42.6, -0.6, 1.2, 0.6), (1.6, 4.2, 42.8, 0.8, 1.2, 0.6)] {
                hair.push(Shape::Tube([x, y, z], [x + dx, y + dy, z + dz], 1.5, 0.3));
            }
        }
    }
    let hair_part = Part { shape: mv(Shape::Or(hair), HEAD), mat: Mat::Hair };
    let ribbon_parts: Vec<Part> = ribbon.into_iter().map(|s| Part { shape: mv(s, HEAD), mat: if kit == Kit::WhiteMage { Mat::Bronze } else { Mat::Wood } }).collect();

    // ---- shells worn over the body
    match kit {
        Kit::WhiteMage => {
            // the hakama flares from the waist to the ankles
            shells.push(Part { shape: mv(Shape::Loft(vec![[2.2, 0.0, 0.3, 6.0, 4.4], [8.0, 0.0, 0.2, 5.4, 3.9], [14.0, 0.0, 0.0, 4.9, 3.4], [19.0, 0.0, 0.0, 4.6, 3.2], [22.8, 0.0, 0.0, 4.0, 2.8]], 2.2), PELVIS), mat: Mat::Trousers });
            // wide sleeves hanging from the forearms
            for (lo, sx) in [(LOWER_R, 1.0f32), (LOWER_L, -1.0)] {
                shells.push(Part { shape: mv(Shape::Boxy([sx * (sh + 0.8), -0.2, 22.0], [1.7, 2.1, 3.0], 1.3), lo), mat: Mat::Shirt });
            }
        }
        Kit::Monk => {
            // baggy trousers, gathered at the ankle
            for (th, sn, sx) in [(THIGH_R, SHIN_R, 1.0f32), (THIGH_L, SHIN_L, -1.0)] {
                shells.push(Part { shape: mv(Shape::Ell([sx * 2.9, 0.2, 14.6], [3.0, 3.0, 4.6]), th), mat: Mat::Trousers });
                shells.push(Part { shape: mv(Shape::Ell([sx * 2.8, 0.3, 6.6], [2.6, 2.7, 4.0]), sn), mat: Mat::Trousers });
            }
            // the sash's tail at her left hip
            shells.push(Part { shape: mv(Shape::Tube([-3.6, 1.2, 20.8], [-4.0, 1.6, 15.6], 1.0, 0.7), PELVIS), mat: Mat::Apron });
        }
        Kit::Fighter => {
            // round pauldrons
            for (up, sx) in [(UPPER_R, 1.0f32), (UPPER_L, -1.0)] {
                shells.push(Part { shape: mv(Shape::Ell([sx * (sh + 0.2), 0.0, 29.6], [2.5, 2.5, 1.9]), up), mat: Mat::Iron });
            }
        }
        Kit::BlackMage => {
            // the robe's skirt: from the waist to the ankles, flaring; blown back and lifted by his casting
            let (blow, lift) = (pose.blow, pose.lift);
            let hem = 2.4 + 3.0 * lift;
            shells.push(Part { shape: mv(Shape::Loft(vec![[hem, 0.0, -1.4 * blow, 6.2 + 1.6 * lift, 4.6 + 1.0 * lift], [8.0, 0.0, -0.8 * blow, 5.4, 3.9], [14.0, 0.0, -0.3 * blow, 4.9, 3.4], [19.0, 0.0, 0.0, 4.6, 3.2], [23.0, 0.0, 0.0, 4.1, 2.8]], 2.2), PELVIS), mat: Mat::Shirt });
            for (lo, sx) in [(LOWER_R, 1.0f32), (LOWER_L, -1.0)] {
                shells.push(Part { shape: mv(Shape::Boxy([sx * (sh + 0.9), -0.3, 21.6], [1.9, 2.2, 3.2], 1.4), lo), mat: Mat::Shirt });
                shells.push(Part { shape: mv(Shape::Tube([sx * (sh + 0.9), 0.4, 20.0], [sx * (sh + 0.9), 0.4, 19.4], 1.6, 1.6), lo), mat: Mat::Bronze });
            }
        }
        Kit::RedMage => {
            // big square pauldrons and a skirt of plates over the hips
            for (up, sx) in [(UPPER_R, 1.0f32), (UPPER_L, -1.0)] {
                shells.push(Part { shape: mv(Shape::Boxy([sx * (sh + 0.3), 0.0, 29.4], [2.4, 2.4, 1.7], 1.0), up), mat: Mat::Iron });
            }
            shells.push(Part { shape: mv(Shape::Cut(Box::new(Shape::Loft(vec![[15.6, 0.0, 0.0, 5.6, 4.0], [18.6, 0.0, 0.0, 5.0, 3.6], [21.0, 0.0, 0.0, 4.6, 3.2]], 2.4)), Box::new(Shape::Boxy([0.0, 4.0, 15.0], [1.4, 2.0, 4.0], 0.2))), PELVIS), mat: Mat::Iron });
        }
        Kit::Bard => {
            // boot cuffs
            for (sn, sx) in [(SHIN_R, 1.0f32), (SHIN_L, -1.0)] {
                shells.push(Part { shape: mv(Shape::Ell([sx * 2.7, 0.0, 8.6], [2.0, 2.0, 1.0]), sn), mat: Mat::Boots });
            }
        }
    }

    // ---- hats
    let mut hat: Vec<Part> = vec![];
    match look.hat {
        Hat::Witch => {
            // a wide brim, a tall cone bending back at the tip, a gold band where they meet
            let z = 44.2;
            // (lofts, not tubes: a tube is a capsule, and a fat short one is a ball)
            hat.push(Part { shape: mv(Shape::Tube([0.6, -1.6, z + 7.6], [2.0, -3.4, z + 10.2], 1.7, 0.4), HEAD), mat: Mat::Trousers });
            hat.push(Part { shape: mv(Shape::Loft(vec![[z + 0.4, 0.0, -0.4, 5.0, 3.6], [z + 4.0, 0.3, -0.9, 3.4, 2.4], [z + 7.8, 0.6, -1.6, 1.8, 1.3]], 2.0), HEAD), mat: Mat::Trousers });
            hat.push(Part { shape: mv(Shape::Loft(vec![[z + 0.2, 0.0, -0.4, 5.3, 3.8], [z + 1.1, 0.0, -0.4, 5.2, 3.75]], 2.0), HEAD), mat: Mat::Bronze });
            hat.push(Part { shape: mv(Shape::Ell([0.0, -0.4, z], [10.0, 6.4, 0.7]), HEAD), mat: Mat::Trousers });
        }
        Hat::Crest => {
            // an open helm over the crown, a gold brow band, a red brush crest from ear to ear
            hat.push(Part { shape: mv(Shape::Boxy([0.0, -0.6, 49.2], [6.4, 1.0, 1.9], 0.6), HEAD), mat: Mat::Trousers });
            hat.push(Part { shape: mv(Shape::And(Box::new(Shape::Loft(inflate(&hs, 1.4, 1.0), 2.4)), Box::new(Shape::Boxy([0.0, 0.0, 42.0], [12.0, 12.0, 0.6], 0.0))), HEAD), mat: Mat::Bronze });
            hat.push(Part { shape: mv(Shape::And(Box::new(Shape::Loft(inflate(&hs, 1.3, 0.9), 2.4)), Box::new(above(42.0))), HEAD), mat: Mat::Iron });
        }
        _ => {}
    }

    // ---- gear: on the tool bone (the right hand; slung on the back when the pose says so) and the left forearm
    let h = piv0[TOOL];
    let lh = mirror(h);
    let at_h = |d: V3| add(h, d);
    let at_l = |d: V3| add(lh, d);
    let mut gear: Vec<Part> = vec![];
    let mut put = |s: Shape, b: usize, mat: Mat| gear.push(Part { shape: mv(s, b), mat });
    match look.tool {
        Tool::Sword => {
            put(Shape::Ell(at_h([0.0, -0.3, 2.2]), [0.8, 0.8, 0.8]), TOOL, Mat::Bronze);
            put(Shape::Boxy(at_h([0.0, 0.6, -1.8]), [2.3, 0.55, 0.5], 0.2), TOOL, Mat::Bronze);
            put(Shape::Tube(at_h([0.0, 0.7, -2.0]), at_h([0.0, 2.8, -12.4]), 1.05, 0.4), TOOL, Mat::Iron);
            // the round shield on the left forearm: boss, rim, face
            put(Shape::Ell(at_l([-0.9, 3.1, 2.2]), [1.1, 0.7, 1.1]), LOWER_L, Mat::Bronze);
            put(Shape::Cut(Box::new(Shape::Ell(at_l([-0.9, 2.2, 2.2]), [4.3, 0.85, 4.7])), Box::new(Shape::Ell(at_l([-0.9, 2.2, 2.2]), [3.5, 2.0, 3.9]))), LOWER_L, Mat::Bronze);
            put(Shape::Ell(at_l([-0.9, 2.2, 2.2]), [4.1, 0.8, 4.5]), LOWER_L, Mat::Iron);
        }
        Tool::Tower => {
            put(Shape::Ell(at_h([0.0, -0.3, 2.2]), [0.8, 0.8, 0.8]), TOOL, Mat::Bronze);
            put(Shape::Boxy(at_h([0.0, 0.6, -1.6]), [1.7, 0.55, 0.5], 0.2), TOOL, Mat::Bronze);
            put(Shape::Tube(at_h([0.0, 0.7, -1.8]), at_h([0.0, 2.2, -8.8]), 1.2, 0.55), TOOL, Mat::Bronze);
            // the tower shield, ankles to chin, carried hanging from the left hand: board, gold rims, boss
            let c = at_l([-0.4, 3.0, -1.2]);
            put(Shape::Ell(add(c, [0.0, 1.9, 1.2]), [2.1, 1.2, 2.1]), LOWER_L, Mat::Bronze);
            for dz in [-10.6f32, 10.6] {
                put(Shape::Boxy(add(c, [0.0, 0.2, dz]), [6.0, 1.9, 0.9], 0.3), LOWER_L, Mat::Bronze);
            }
            for dx in [-5.4f32, 5.4] {
                put(Shape::Boxy(add(c, [dx, -0.6, 0.0]), [0.8, 2.0, 11.0], 0.3), LOWER_L, Mat::Bronze);
            }
            put(Shape::Boxy(c, [5.8, 1.4, 11.2], 0.8), LOWER_L, Mat::Iron);
        }
        Tool::Crook => {
            put(Shape::Ell(at_h([1.2, 5.2, 19.0]), [0.85, 0.85, 1.0]), TOOL, Mat::Gem);
            let top = at_h([1.2, 2.2, 20.6]);
            for (a, b) in [([0.0f32, 0.0f32, 0.0f32], [0.0f32, 1.4f32, 2.2f32]), ([0.0, 1.4, 2.2], [0.0, 3.2, 2.0]), ([0.0, 3.2, 2.0], [0.0, 4.1, 0.2])] {
                put(Shape::Tube(add(top, a), add(top, b), 0.9, 0.8), TOOL, Mat::Wood);
            }
            put(Shape::Tube(at_h([1.2, 2.2, -13.2]), top, 0.9, 0.9), TOOL, Mat::Wood);
            put(Shape::Tube(at_h([1.2, 2.2, 15.4]), at_h([1.2, 2.2, 16.6]), 1.2, 1.2), TOOL, Mat::Bronze);
        }
        Tool::Wand => {
            put(Shape::Ell(at_h([0.0, 3.3, 5.7]), [1.1, 1.1, 1.1]), TOOL, Mat::Gem);
            put(Shape::Tube(at_h([0.0, 2.6, 4.5]), at_h([0.0, 3.0, 5.1]), 0.8, 0.8), TOOL, Mat::Bronze);
            put(Shape::Tube(at_h([0.0, -0.3, -0.9]), at_h([0.0, 3.0, 5.1]), 0.55, 0.4), TOOL, Mat::Wood);
        }
        Tool::Flute => {
            put(Shape::Tube(at_h([0.0, 0.2, 1.6]), at_h([0.0, 1.8, -7.4]), 0.55, 0.5), TOOL, Mat::Iron);
        }
        _ => {}
    }

    // ---- the face marks, at points on the front of the head
    let surface = |x: f32, z: f32| (0..120).map(|k| 8.0 - k as f32 * 0.1).find(|&y| head.d([x, y, z]) <= 0.0).unwrap_or(4.0);
    let at = |x: f32, z: f32| moves[HEAD].apply(scale([x, surface(x, z), z]));
    let eye_z = 38.4;
    let (le, re) = eyes(look.iris, look.pal.skin, look.pal.hair, male);
    let mouth = mix(MOUTH, look.pal.skin[2], 0.35);
    let mut feats = vec![
        Feat { at: at(-2.5, eye_z), px: le, reach: 3.0 },
        Feat { at: at(2.5, eye_z), px: re, reach: 3.0 },
    ];
    let mz = 34.6;
    if look.glasses {
        // round rims about each eye and a bridge between them
        let rim = look.pal.trim[2];
        let ring: Vec<(i32, i32, [u8; 3])> = [(-2, 0), (-2, 1), (-2, 2), (2, 0), (2, 1), (2, 2), (-1, -1), (0, -1), (1, -1), (-1, 3), (0, 3), (1, 3)].iter().map(|&(u, v)| (u, v, rim)).collect();
        feats.insert(0, Feat { at: at(-2.5, eye_z), px: ring.clone(), reach: 3.4 });
        feats.insert(0, Feat { at: at(2.5, eye_z), px: ring, reach: 3.4 });
        feats.push(Feat { at: at(0.0, eye_z), px: vec![(-1, 0, rim), (0, 0, rim)], reach: 3.0 });
    }
    // a subtle anime nose (Heph 2026-12-20: "Is there room for subtle anime noses?"): one soft shade px just right
    // of centre, halfway between the eyes and the mouth, as if the key light from the upper left cast it; FOLK_NOSE
    // 0 none, 1 soft (default), 2 darker, 3 soft with a lit bridge px above it
    let nose: u32 = std::env::var("FOLK_NOSE").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let sk = look.pal.skin;
    let nz = 36.3;
    match nose {
        1 => feats.push(Feat { at: at(0.4, nz), px: vec![(0, 0, mix(sk[1], sk[2], 0.55))], reach: 2.5 }),
        2 => feats.push(Feat { at: at(0.4, nz), px: vec![(0, 0, sk[1])], reach: 2.5 }),
        3 => feats.push(Feat { at: at(0.4, nz), px: vec![(-1, -1, sk[3]), (0, 0, mix(sk[1], sk[2], 0.55))], reach: 2.5 }),
        _ => {}
    }
    feats.push(Feat { at: at(0.0, mz), px: if male { vec![(-1, 0, mouth), (0, 0, mouth)] } else { vec![(0, 0, mouth)] }, reach: 2.5 });

    let mut all = vec![];
    all.extend(gear);
    all.extend(hat);
    all.extend(ribbon_parts);
    all.push(hair_part);
    all.extend(head_parts);
    all.extend(shells);
    all.extend(parts);
    let bones = ORDER.iter().filter(|&&b| b != PELVIS && b != TOOL).map(|&b| (moves[PARENT[b]].apply(piv[PARENT[b]]), moves[b].apply(piv[b]))).collect();
    Figure {
        parts: all,
        face: vec![],
        face2: vec![],
        feats,
        head: moves[HEAD].apply(scale([0.0, 0.0, 40.0])),
        carry: moves[HEAD],
        hips: moves[PELVIS],
        hands: [moves[LOWER_R].apply(piv[TOOL]), moves[LOWER_L].apply(mirror(piv[TOOL]))],
        marks: [moves[LOWER_R].apply(add(piv[TOOL], scale([0.0, 2.0, -7.6]))), moves[LOWER_L].apply(mirror(piv[TOOL]))],
        feet: [moves[FOOT_R].apply(piv[FOOT_R]), moves[FOOT_L].apply(piv[FOOT_L])],
        bones,
        pal: look.pal,
        roots: match kit {
            // the braids' roots (left, right) then the sashes' (left, right): see people::monk_roots
            Kit::Monk => [-1.0f32, 1.0].iter().map(|&sx| moves[HEAD].apply(scale([sx * 7.4, -2.2, 42.6]))).chain([-1.0f32, 1.0].iter().map(|&sx| moves[PELVIS].apply(scale([sx * 3.6, -1.8, 17.2])))).collect(),
            Kit::WhiteMage => [-1.0f32, 1.0].iter().map(|&sx| moves[HEAD].apply(scale([sx * 5.4, 0.6, 34.4]))).collect(),
            Kit::BlackMage => [-3.4f32, 0.0, 3.4].iter().map(|&dx| moves[HEAD].apply(scale([dx, -4.6, 40.0]))).collect(),
            _ => vec![],
        },
    }
}

impl Shape {
    /// A copy (shapes hold no shared state but a body's Arc).
    pub fn clone_shape(&self) -> Shape {
        match self {
            Shape::Ell(c, r) => Shape::Ell(*c, *r),
            Shape::Tube(a, b, ra, rb) => Shape::Tube(*a, *b, *ra, *rb),
            Shape::Boxy(c, h, r) => Shape::Boxy(*c, *h, *r),
            Shape::Cut(a, b) => Shape::Cut(Box::new(a.clone_shape()), Box::new(b.clone_shape())),
            Shape::And(a, b) => Shape::And(Box::new(a.clone_shape()), Box::new(b.clone_shape())),
            Shape::Moved(a, r) => Shape::Moved(Box::new(a.clone_shape()), Rigid { m: r.m, t: r.t }),
            Shape::Loft(v, n) => Shape::Loft(v.clone(), *n),
            Shape::Or(v) => Shape::Or(v.iter().map(|a| a.clone_shape()).collect()),
            Shape::Group(all, k, i, r) => Shape::Group(all.clone(), *k, *i, r.as_ref().map(|b| Box::new(b.clone_shape()))),
        }
    }
}
