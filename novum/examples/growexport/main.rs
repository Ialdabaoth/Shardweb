//! Grows nOvum's trees (grow.rs) and small plants (plants.rs) and writes them into the novum assets as objects the
//! engine lights by their normals: for each, `sheets/grown-<name>.png` (painted as the upper-left light shows it),
//! `sheets/grown-<name>.n.png` (normal, ramp and bias per pixel) and `ramps.png`. Each also gets a `-flat` twin with
//! the same pixels and no normals, lit the old way, to compare. objects.json gains (or has replaced) these objects.
//!
//!   cargo run --release --example growexport

#[allow(dead_code)]
#[path = "../novum/grow.rs"]
mod grow;
#[allow(dead_code)]
#[path = "../novum/plants.rs"]
mod plants;
#[allow(dead_code)]
#[path = "../novum/cave.rs"]
mod cave;
#[allow(dead_code)]
#[path = "../novum/land.rs"]
mod land;
#[allow(dead_code)]
#[path = "../novum/ecology.rs"]
mod ecology;
#[allow(dead_code)]
#[path = "../novum/people.rs"]
mod people;

use grow::{draw, species, Grove, Sheet};
use serde_json::{json, Value};
use std::path::Path;

const DIR: &str = "examples/novum/assets";

fn save(name: &str, s: &Sheet, sway: f32, solid: Option<f32>, flat: bool, out: &mut Vec<Value>) {
    let (w, h) = ((s.w * s.count) as u32, s.h as u32);
    // (`flat`: also a copy without normals, to compare the lighting; the big trees go without)
    for (id, normals) in [(format!("grown-{name}"), true), (format!("grown-{name}-flat"), false)].into_iter().take(if flat { 2 } else { 1 }) {
        let file = format!("sheets/{id}.png");
        susuki::render::write_png(&Path::new(DIR).join(&file), &s.rgba, w, h).expect("write sheet");
        let n = Path::new(DIR).join(format!("sheets/{id}.n.png"));
        if normals {
            susuki::render::write_png(&n, &s.normals, w, h).expect("write normals");
        } else {
            let _ = std::fs::remove_file(&n);
        }
        let mut o = json!({
            "id": id, "name": format!("Grown {name}"), "w": s.w, "h": s.h, "count": s.count,
            "view": s.w * 4, "pos": [s.w * 2, (s.w as f32 * 2.9) as u32], "shadowSlice": 1, "lightScale": 1,
            "maxSpacing": 1.5, "loop": 0, "fps": 8, "rate": 120, "bob": null, "parts": [],
            "paints": [{"name": "Grown", "emissive": [], "blink": [], "frames": [file], "parts": []}],
            "sway": sway,
        });
        if let Some(r) = solid {
            o["solid"] = json!(r);
        }
        out.push(o);
    }
}

/// The insects (examples/novum/insects.rs): each a single slice a few px across, flown at a height by the game.
/// `frames`: (pixels as (x, y, colour), w, h) per frame; `paints`: (name, emissive colours, the frames' colours
/// swapped (from, to)).
fn bug(id: &str, w: usize, h: usize, frames: &[Vec<(usize, usize, [u8; 3])>], paints: &[(&str, Vec<[u8; 3]>, Vec<([u8; 3], [u8; 3])>)], fps: u32, out: &mut Vec<Value>) {
    let mut ps = Vec::new();
    for (pi, (name, emissive, swap)) in paints.iter().enumerate() {
        let mut files = Vec::new();
        for (fi, px) in frames.iter().enumerate() {
            let mut rgba = vec![0u8; w * h * 4];
            for &(x, y, c) in px {
                let c = swap.iter().find(|s| s.0 == c).map_or(c, |s| s.1);
                rgba[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
            let file = format!("sheets/{id}-{pi}-f{fi}.png");
            susuki::render::write_png(&Path::new(DIR).join(&file), &rgba, w as u32, h as u32).expect("write bug");
            files.push(file);
        }
        ps.push(json!({"name": name, "emissive": emissive, "blink": [], "frames": files, "parts": []}));
    }
    out.push(json!({
        "id": id, "name": id, "w": w, "h": h, "count": 1, "view": 16, "pos": [8, 12], "shadowSlice": 0, "lightScale": 1,
        "maxSpacing": 1.5, "loop": 0, "fps": fps, "rate": 120, "bob": null, "parts": [], "paints": ps, "sway": 0.0,
    }));
}

/// A person (people.rs) as one object lit by its normals, `person-<name>`: its frames played at `fps`.
fn person(name: &str, frames: &[Sheet], fps: u32, emissive: &[[u8; 3]], out: &mut Vec<Value>) {
    let s = &frames[0];
    let (w, h) = ((s.w * s.count) as u32, s.h as u32);
    let id = format!("person-{name}");
    let mut files = Vec::new();
    for (k, f) in frames.iter().enumerate() {
        let file = if frames.len() == 1 { format!("sheets/{id}.png") } else { format!("sheets/{id}-f{k}.png") };
        susuki::render::write_png(&Path::new(DIR).join(&file), &f.rgba, w, h).expect("write sheet");
        susuki::render::write_png(&Path::new(DIR).join(file.replace(".png", ".n.png")), &f.normals, w, h).expect("write normals");
        files.push(file);
    }
    out.push(json!({
        "id": id, "name": format!("Person: {name}"), "w": s.w, "h": s.h, "count": s.count,
        "view": s.w * 4, "pos": [s.w * 2, (s.w as f32 * 2.9) as u32], "shadowSlice": 1, "lightScale": 1,
        "maxSpacing": 1.5, "loop": 0, "fps": fps, "rate": 120, "bob": null, "parts": [],
        "paints": [{"name": name, "emissive": emissive, "blink": [], "frames": files, "parts": []}],
        "sway": 0.0,
    }));
}

/// A glowing effect object: voxels (x, y, z, colour) per frame, every colour emissive; one paint per palette swap.
fn fx(id: &str, w: usize, h: usize, count: usize, frames: &[Vec<(usize, usize, usize, [u8; 3])>], paints: &[(&str, Vec<([u8; 3], [u8; 3])>)], fps: u32, out: &mut Vec<Value>) {
    let mut ps = Vec::new();
    for (pi, (name, swap)) in paints.iter().enumerate() {
        let mut files = Vec::new();
        let mut lit: Vec<[u8; 3]> = Vec::new();
        for (fi, vox) in frames.iter().enumerate() {
            let mut rgba = vec![0u8; w * count * h * 4];
            for &(x, y, z, c) in vox {
                if x >= w || y >= h || z >= count {
                    continue;
                }
                let c = swap.iter().find(|s| s.0 == c).map_or(c, |s| s.1);
                if !lit.contains(&c) {
                    lit.push(c);
                }
                let i = (y * w * count + z * w + x) * 4;
                rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
            let file = format!("sheets/{id}-{pi}-f{fi}.png");
            susuki::render::write_png(&Path::new(DIR).join(&file), &rgba, (w * count) as u32, h as u32).expect("write fx");
            files.push(file);
        }
        ps.push(json!({"name": name, "emissive": lit, "blink": [], "frames": files, "parts": []}));
    }
    out.push(json!({
        "id": id, "name": id, "w": w, "h": h, "count": count, "view": w * 4, "pos": [w * 2, w * 3], "shadowSlice": 1000, "lightScale": 1,
        "veil": id == "fx-heat" || id == "fx-smoke" || id == "fx-gem",
        "maxSpacing": 1.5, "loop": 0, "fps": fps, "rate": 120, "bob": null, "parts": [], "paints": ps, "sway": 0.0,
    }));
}

/// Spell effects (Heph 2026-12-18: tai chi gathers, the energy widens into spinning spell circles, the effect
/// blasts out of them): a circle lying on the ground, a circle standing on edge (its marks turning, 8 frames),
/// a spark and an ember. Paints: lightning (0), fire (1).
fn spell_fx(out: &mut Vec<Value>) {
    const A: [u8; 3] = [120, 230, 255];
    const B: [u8; 3] = [236, 252, 255];
    let swaps: Vec<(&str, Vec<([u8; 3], [u8; 3])>)> = vec![("Lightning", vec![]), ("Fire", vec![(A, [255, 140, 40]), (B, [255, 236, 150])]), ("Dust", vec![(A, [128, 116, 104]), (B, [186, 174, 156])]), ("Aura", vec![(A, [255, 70, 50]), (B, [255, 214, 120])]), ("Bless", vec![(A, [255, 226, 150]), (B, [255, 252, 236])]), ("Fear", vec![(A, [140, 78, 226]), (B, [222, 184, 255])]), ("Heal", vec![(A, [104, 226, 116]), (B, [228, 255, 190])]), ("Cleanse", vec![(A, [86, 168, 255]), (B, [222, 244, 255])])];
    // rings with marks at angle `turn`: (u, v) in a plane of n x n
    let ring = |n: usize, turn: f32| -> Vec<(usize, usize, [u8; 3])> {
        let c = (n as f32 - 1.0) * 0.5;
        let mut v = Vec::new();
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (x as f32 - c, y as f32 - c);
                let (r, a) = ((dx * dx + dy * dy).sqrt() / c, dy.atan2(dx) - turn);
                let spoke = (a * 3.0).sin().abs();
                let star = (a * 1.5).cos().abs();
                let on = (r > 0.92 && r <= 1.0) || (r > 0.7 && r < 0.76) || (r > 0.76 && r < 0.92 && spoke > 0.93) || (r < 0.7 && r > 0.2 && (r * star - 0.33).abs() < 0.045) || r < 0.08;
                if on {
                    v.push((x, y, if r > 0.92 || r < 0.08 { B } else { A }));
                }
            }
        }
        v
    };
    let flat: Vec<_> = ring(49, 0.0).into_iter().map(|(x, y, c)| (x, y, 0, c)).collect();
    fx("fx-circle", 49, 49, 1, &[flat], &swaps, 1, out);
    let up: Vec<Vec<_>> = (0..8).map(|k| ring(33, k as f32 * std::f32::consts::TAU / 24.0).into_iter().map(|(x, z, c)| (x, 0, z, c)).collect()).collect();
    fx("fx-circle-up", 33, 1, 33, &up, &swaps, 16, out);
    fx("fx-spark", 2, 2, 2, &[(0..8).map(|k| (k & 1, (k >> 1) & 1, k >> 2, if k % 3 == 0 { A } else { B })).collect()], &swaps, 1, out);
    let mut ember = Vec::new();
    for z in 0..4usize {
        for y in 0..4usize {
            for x in 0..4usize {
                let d = (x as f32 - 1.5).abs() + (y as f32 - 1.5).abs() + (z as f32 - 1.5).abs();
                if d < 3.2 {
                    ember.push((x, y, z, if d < 1.6 { B } else { A }));
                }
            }
        }
    }
    fx("fx-ember", 4, 4, 4, &[ember], &swaps, 1, out);
    // the White Mage's motes: a petal (a flat fleck turning over as it falls: three frames), in blossom pink,
    // snow white and firefly gold
    const P: [u8; 3] = [255, 176, 200];
    const Q: [u8; 3] = [255, 232, 240];
    let petal = vec![
        vec![(0, 1, 0, P), (1, 1, 0, Q), (2, 1, 0, P), (1, 0, 0, P), (1, 2, 0, P)],
        vec![(0, 1, 0, P), (1, 1, 0, Q), (2, 1, 0, P)],
        vec![(1, 0, 0, P), (1, 1, 0, Q), (1, 2, 0, P)],
        vec![(0, 0, 0, P), (1, 1, 0, Q), (2, 2, 0, P)],
    ];
    fx("fx-petal", 3, 3, 1, &petal, &[("Blossom", vec![]), ("Snow", vec![(P, [200, 226, 255]), (Q, [255, 255, 255])]), ("Firefly", vec![(P, [220, 255, 120]), (Q, [255, 255, 210])]), ("Ash", vec![(P, [74, 46, 104]), (Q, [156, 108, 214])]), ("Leaf", vec![(P, [104, 214, 104]), (Q, [230, 255, 168])]), ("Drop", vec![(P, [112, 186, 255]), (Q, [240, 250, 255])])], 5, out);
    // a live volume's cells (main.rs Volume): a hot cell by its temperature, white to yellow, orange, red and a
    // dull ember; and smoke, which does not shine
    {
        const H: [u8; 3] = [255, 250, 224];
        let cube: Vec<(usize, usize, usize, [u8; 3])> = (0..27).map(|i| (i % 3, i / 3 % 3, i / 9, H)).collect();
        fx("fx-heat", 3, 3, 3, &[cube], &[
            ("White", vec![]), ("Yellow", vec![(H, [255, 216, 96])]), ("Orange", vec![(H, [255, 142, 40])]), ("Red", vec![(H, [220, 62, 26])]), ("Ember", vec![(H, [132, 34, 24])]),
            ("Charge white", vec![(H, [244, 252, 255])]), ("Charge cyan", vec![(H, [120, 232, 255])]), ("Charge blue", vec![(H, [70, 130, 255])]),
            ("Frost white", vec![(H, [250, 254, 255])]), ("Frost blue", vec![(H, [170, 214, 250])]),
            ("Gold dust", vec![(H, [255, 234, 164])]), ("Violet", vec![(H, [176, 104, 255])]), ("Violet dim", vec![(H, [100, 52, 176])]),
            ("Leaf", vec![(H, [136, 240, 136])]), ("Lime", vec![(H, [228, 255, 170])]), ("Water", vec![(H, [104, 184, 255])]), ("Foam", vec![(H, [232, 246, 255])]),
        ], 1, out);
        const S: [u8; 3] = [64, 56, 62];
        let mut puff = Vec::new();
        for z in 0..3usize {
            for y in 0..4usize {
                for x in 0..4usize {
                    let corner = (x == 0 || x == 3) && (y == 0 || y == 3);
                    if !(corner && z != 1) {
                        puff.push((x, y, z, if z == 2 { [92, 82, 88] } else { S }));
                    }
                }
            }
        }
        // a cell of a diamond shell (main.rs RedCast): clear, ice, lilac and rose faces that do not shine, and a
        // white glint that does
        {
            let cube: Vec<(usize, usize, usize, [u8; 3])> = (0..27).map(|i| (i % 3, i / 3 % 3, i / 9, H)).collect();
            fx("fx-gem", 3, 3, 3, &[cube], &[("Clear", vec![(H, [196, 236, 250])]), ("Ice", vec![(H, [142, 200, 244])]), ("Lilac", vec![(H, [204, 188, 250])]), ("Rose", vec![(H, [250, 208, 228])]), ("Glint", vec![])], 1, out);
            if let Some(o) = out.last_mut() {
                for p in o["paints"].as_array_mut().unwrap().iter_mut().take(4) {
                    p["emissive"] = json!([]);
                }
            }
        }
        fx("fx-smoke", 4, 4, 3, &[puff], &[("Dark", vec![]), ("Pale", vec![(S, [112, 104, 108]), ([92, 82, 88], [146, 138, 140])]), ("Shadow", vec![(S, [30, 20, 46]), ([92, 82, 88], [56, 36, 82])])], 1, out);
        if let Some(o) = out.last_mut() {
            for p in o["paints"].as_array_mut().unwrap() {
                p["emissive"] = json!([]);
            }
        }
    }
    // a lily pad lying on the water (land.rs pond_life): a round leaf with its notch; in flower, pink or white
    {
        const D: [u8; 3] = [38, 118, 72];
        const L: [u8; 3] = [84, 170, 86];
        const F: [u8; 3] = [246, 150, 190];
        const G: [u8; 3] = [255, 226, 240];
        let mut v = Vec::new();
        for y in 0..7usize {
            for x in 0..7usize {
                let (dx, dy) = (x as f32 - 3.0, y as f32 - 3.0);
                let r = (dx * dx + dy * dy).sqrt();
                let notch = dx > 0.4 && dy.abs() < dx * 0.45;
                if r < 3.3 && !notch {
                    v.push((x, y, 0, if r > 2.3 || (x + y) % 3 == 0 { D } else { L }));
                }
            }
        }
        for (x, y, c) in [(2usize, 3usize, F), (3, 2, F), (2, 2, G), (3, 3, F)] {
            v.push((x, y, 1, c));
        }
        fx("fx-lily", 7, 7, 2, &[v], &[("Pad", vec![(F, L), (G, L)]), ("Pink", vec![]), ("White", vec![(F, [250, 250, 240]), (G, [255, 232, 120])])], 1, out);
        if let Some(o) = out.last_mut() {
            for p in o["paints"].as_array_mut().unwrap() {
                p["emissive"] = json!([]);
            }
            o["shadowSlice"] = json!(1000);
        }
    }
    // what a spell leaves on the ground: a ragged patch, burnt or frosted
    {
        const A: [u8; 3] = [34, 27, 30];
        const B: [u8; 3] = [60, 45, 40];
        let mut v = Vec::new();
        for y in 0..19usize {
            for x in 0..19usize {
                let (dx, dy) = (x as f32 - 9.0, y as f32 - 9.0);
                let r = (dx * dx + dy * dy).sqrt() / 9.5;
                let h = ((x * 73 + y * 151 + x * y * 31) % 97) as f32 / 97.0;
                if r < 0.45 + h * 0.55 {
                    v.push((x, y, 0, if r < 0.3 + h * 0.3 { A } else { B }));
                }
            }
        }
        fx("fx-mark", 19, 19, 1, &[v], &[("Scorch", vec![]), ("Frost", vec![(A, [236, 246, 252]), (B, [188, 220, 238])])], 1, out);
        if let Some(o) = out.last_mut() {
            for p in o["paints"].as_array_mut().unwrap() {
                p["emissive"] = json!([]);
            }
            o["shadowSlice"] = json!(1000);
        }
    }
}

fn bugs(out: &mut Vec<Value>) {
    const AMBER: [u8; 3] = [236, 174, 40];
    const AMBER2: [u8; 3] = [255, 226, 120];
    // bee: one px, glinting as its wings beat
    bug("bug-bee", 1, 1, &[vec![(0, 0, AMBER)], vec![(0, 0, AMBER2)]], &[("Honeybee", vec![], vec![])], 20, out);
    // butterfly: wings open (three px across) and shut (one), body dark between
    const WING: [u8; 3] = [250, 250, 236];
    const TIP: [u8; 3] = [210, 214, 220];
    const BODY: [u8; 3] = [52, 44, 40];
    let open = vec![(0, 0, WING), (2, 0, WING), (0, 1, TIP), (2, 1, TIP), (1, 0, BODY), (1, 1, BODY)];
    let shut = vec![(1, 0, WING), (1, 1, TIP)];
    bug("bug-butterfly", 3, 2, &[open.clone(), open, shut], &[
        ("Cabbage white", vec![], vec![]),
        ("Brimstone", vec![], vec![(WING, [246, 232, 96]), (TIP, [214, 200, 70])]),
        ("Tortoiseshell", vec![], vec![(WING, [232, 120, 44]), (TIP, [70, 60, 90])]),
        ("Common blue", vec![], vec![(WING, [120, 160, 250]), (TIP, [200, 214, 250])]),
    ], 10, out);
    // firefly: a dark speck, and the same speck lit (a lamp)
    const DARK: [u8; 3] = [70, 60, 34];
    const GLOW: [u8; 3] = [214, 255, 118];
    bug("bug-firefly", 1, 1, &[vec![(0, 0, DARK)]], &[("Dark", vec![], vec![]), ("Lit", vec![GLOW], vec![(DARK, GLOW)])], 1, out);
    // dragonfly: a long body along x, pale wings across it
    const BLUE: [u8; 3] = [60, 150, 210];
    const TAIL: [u8; 3] = [40, 110, 170];
    const GAUZE: [u8; 3] = [206, 232, 250];
    let fly = vec![(0, 1, BLUE), (1, 1, BLUE), (2, 1, TAIL), (3, 1, TAIL), (1, 0, GAUZE), (1, 2, GAUZE)];
    let fly2 = vec![(0, 1, BLUE), (1, 1, BLUE), (2, 1, TAIL), (3, 1, TAIL), (0, 0, GAUZE), (0, 2, GAUZE)];
    bug("bug-dragonfly", 4, 3, &[fly, fly2], &[("Blue hawker", vec![], vec![]), ("Emerald", vec![], vec![(BLUE, [70, 190, 110]), (TAIL, [44, 140, 90])])], 24, out);
}

/// The same sheet at half the height: slice z of the new one is the upper of slices 2z and 2z + 1 where it has a
/// pixel, else the lower, so nothing thin is lost.
fn half_height(s: &Sheet) -> Sheet {
    let mut out = Sheet::new(s.w, s.h, s.count.div_ceil(2));
    for z in 0..out.count {
        for y in 0..s.h {
            for x in 0..s.w {
                let at = |z: usize| ((y * s.w * s.count) + z * s.w + x) * 4;
                let up = (2 * z + 1).min(s.count - 1);
                let from = if s.rgba[at(up) + 3] > 0 { at(up) } else { at(2 * z) };
                let to = ((y * out.w * out.count) + z * out.w + x) * 4;
                out.rgba[to..to + 4].copy_from_slice(&s.rgba[from..from + 4]);
                out.normals[to..to + 4].copy_from_slice(&s.normals[from..from + 4]);
            }
        }
    }
    out
}

/// Boulders (land.rs rocks): a few lumps run together and cut in facets, warm pale stone lit by its normals; the
/// mossy ones green wherever they face up.
fn boulders(out: &mut Vec<Value>) {
    const STONE: [[u8; 3]; 4] = [[66, 54, 66], [128, 108, 104], [190, 168, 146], [236, 222, 196]];
    const MOSSY: [[u8; 3]; 4] = [[30, 66, 58], [58, 112, 60], [104, 158, 66], [164, 200, 92]];
    for shape in 0..3i32 {
        for mossy in [false, true] {
            let (w, count) = (24usize, 15usize);
            let mut s = Sheet::new(w, w, count);
            let h = |k: i32| novum_hash(shape, k);
            let lumps: Vec<([f32; 3], [f32; 3])> = (0..4).map(|k| {
                let c = [12.0 + (h(k * 5) - 0.5) * 9.0, 12.0 + (h(k * 5 + 1) - 0.5) * 9.0, 2.0 + h(k * 5 + 2) * 3.5];
                let r = [4.0 + h(k * 5 + 3) * 4.0, 4.0 + h(k * 5 + 4) * 4.0, 4.0 + h(k * 5 + 2) * 5.0];
                (c, r)
            }).collect();
            let field = |p: [f32; 3]| -> f32 {
                let mut best = f32::MAX;
                for (c, r) in &lumps {
                    // between a ball and a box: blocky lumps
                    let d = [((p[0] - c[0]) / r[0]).abs(), ((p[1] - c[1]) / r[1]).abs(), ((p[2] - c[2]) / r[2]).abs()];
                    let v = (d[0].powi(4) + d[1].powi(4) + d[2].powi(4)).powf(0.25) - 1.0;
                    best = best.min(v * r[0].min(r[1]).min(r[2]));
                }
                best
            };
            for z in 0..count as i32 {
                for y in 0..w as i32 {
                    for x in 0..w as i32 {
                        let p = [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5];
                        if field(p) > 0.0 {
                            continue;
                        }
                        let e = 0.8;
                        let g = [field([p[0] + e, p[1], p[2]]) - field([p[0] - e, p[1], p[2]]), field([p[0], p[1] + e, p[2]]) - field([p[0], p[1] - e, p[2]]), field([p[0], p[1], p[2] + e]) - field([p[0], p[1], p[2] - e])];
                        // facets: the normal snapped to a few directions
                        let n = grow::unit([(g[0] * 2.2).round(), (g[1] * 2.2).round(), (g[2] * 2.2).round() + 0.01]);
                        let grain = (novum_hash(x * 31 + z * 7, y * 17 + shape) - 0.5) * 0.12;
                        let up = n[2] > 0.55 && novum_hash(x / 2 + shape * 9, y / 2 + z) < 0.8;
                        let ramp = if mossy && up { &MOSSY } else { &STONE };
                        s.set_lit(z, x, y, ramp, n, grow::lit_std(n, grow::LIGHT) + grain);
                    }
                }
            }
            save(&format!("{}-{shape}", if mossy { "mossrock" } else { "boulder" }), &s, 0.0, None, true, out);
        }
    }
}

fn novum_hash(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B9) ^ (b as u32).wrapping_mul(0x85EB_CA6B) ^ 0x1234_5678;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65536.0
}

fn main() {
    // SKELETON=who:a,b,c prints a skeleton (from, to per bone) for those frames and stops. who: monk-kata,
    // red-kata, mage-cast, bless-cast, or a class name for its idle (fighter, thief, white-mage, black-mage,
    // green-mage, smith, monk, sage, red-mage, bard)
    // MOCAP=dir: the Monk's motion capture front kick (people::front_kick), every frame, side on and three-quarter,
    // plus the posed skeleton of each frame as text (bones.txt: frame view from.xyz to.xyz)
    if let Ok(dir) = std::env::var("MOCAP") {
        use people::folk::Kit;
        let clip = match std::env::var("MOCAP_FILE") {
            // several files, comma separated, play one after another
            Ok(f) => people::Clip::parse(&f.split(',').map(|f| std::fs::read_to_string(f).expect("read clip")).collect::<String>(), 20.0),
            Err(_) => people::front_kick(),
        };
        let mut bones = String::new();
        for k in 0..clip.frames.len() {
            for (view, yaw) in [("side", 1.5708f32), ("three", 0.7)] {
                let mut pose = clip.pose(k);
                pose.turn[people::PELVIS][2] += yaw;
                let fig = people::folk::folk(Kit::Monk, &pose);
                for (a, b) in &fig.bones {
                    bones += &format!("{k} {view} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2}\n", a[0], a[1], a[2], b[0], b[1], b[2]);
                }
                let (rgba, w, h) = grow::preview(&people::grounded(&fig, 64, 64, 84).0, 1, [70, 120, 60]);
                susuki::render::write_png(Path::new(&format!("{dir}/kick-{view}-{k:02}.png")), &rgba, w as u32, h as u32).expect("write");
            }
        }
        std::fs::write(format!("{dir}/bones.txt"), bones).expect("write bones");
        return;
    }
    // ROUTINE=dir: every 4th frame of each attack routine, on the rebuilt folk (new-*) and the old body (old-*)
    if let Ok(dir) = std::env::var("ROUTINE") {
        let step: usize = std::env::var("STEP").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
        let routines: [(&str, people::Look, usize, fn(usize) -> people::Pose); 4] = [
            ("monk", people::MONK, people::KATA_FRAMES, people::monk_kata),
            ("bm", people::BLACK_MAGE, people::CAST_FRAMES, |k| people::cast_kata(k, true)),
            ("wm", people::WHITE_MAGE, people::CAST_FRAMES, people::bless_kata),
            ("rm", people::RED_MAGE, people::RED_FRAMES, people::red_kata),
        ];
        for old in [false, true] {
            if old {
                std::env::set_var("OLD_FOLK", "1");
            }
            for (name, look, n, f) in &routines {
                if std::env::var("ROUTINE_ONLY").map_or(false, |o| o != *name) || (old && std::env::var("ROUTINE_NEW").is_ok()) {
                    continue;
                }
                for k in (0..*n).step_by(step) {
                    // ROUTINE_YAW: turn her (radians; "game" = side on as the game shows the Monk, plus her spin)
                    let mut pose = f(k);
                    let yaw = match std::env::var("ROUTINE_YAW").as_deref() {
                        Ok("game") if *name == "monk" => 1.5708 + people::kata_motion(k as f32 / people::KATA_FPS).0,
                        Ok(v) => v.parse().unwrap_or(0.0),
                        _ => 0.0,
                    };
                    pose.turn[people::PELVIS][2] += yaw;
                    let (rgba, w, h) = grow::preview(&people::grounded(&people::person(look, &pose, &people::MID), 64, 64, 84).0, 1, [70, 120, 60]);
                    susuki::render::write_png(Path::new(&format!("{dir}/{}-{name}-{k:02}.png", if old { "old" } else { "new" })), &rgba, w as u32, h as u32).expect("write");
                }
            }
        }
        return;
    }
    // FOLK_ANIM=dir: the rebuilt folk moving: idle, and walking four ways, one png a frame
    if let Ok(dir) = std::env::var("FOLK_ANIM") {
        use people::folk::Kit;
        let n: usize = std::env::var("FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(24);
        let who = [("monk", Kit::Monk, people::MONK, people::GRACE), ("white-mage", Kit::WhiteMage, people::WHITE_MAGE, people::CALM), ("bard", Kit::Bard, people::BARD, people::CALM), ("fighter", Kit::Fighter, people::FIGHTER, people::STOMP), ("black-mage", Kit::BlackMage, people::BLACK_MAGE, people::CALM), ("red-mage", Kit::RedMage, people::RED_MAGE, people::STOMP), ("fighter-gold", Kit::Fighter, people::folk::FIGHTER_GOLD, people::STOMP)];
        let views = [("idle", -1.0f32), ("front", 0.0), ("three", 0.7), ("side", 1.5708), ("back", 3.1416)];
        let mut jobs = vec![];
        for (name, kit, look, bearing) in who {
            for (view, yaw) in views {
                for k in 0..n {
                    jobs.push((name, kit, look, bearing, view, yaw, k));
                }
            }
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|sc| {
            for _ in 0..4 {
                sc.spawn(|| loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(&(name, kit, look, bearing, view, yaw, k)) = jobs.get(i) else { break };
                    let mut pose = if yaw < 0.0 { people::stance(name.trim_end_matches("-gold"), k) } else { people::gait(k, &bearing) };
                    pose.tail = true;
                    pose.turn[people::PELVIS][2] += yaw.max(0.0);
                    let fig = people::folk::folk_as(kit, &look, &pose);
                    if std::env::var("FOLK_BONES").is_ok() && k == 0 {
                        for (a, b) in &fig.bones {
                            println!("{name} {view} {:.2} {:.2} {:.2} -> {:.2} {:.2} {:.2}", a[0], a[1], a[2], b[0], b[1], b[2]);
                        }
                    }
                    let (rgba, w, h) = grow::preview(&people::grounded(&fig, 60, 60, 72).0, 1, [70, 120, 60]);
                    susuki::render::write_png(Path::new(&format!("{dir}/{name}-{view}-{k:02}.png")), &rgba, w as u32, h as u32).expect("write preview");
                });
            }
        });
        return;
    }
    // FOLK=dir: the rebuilt folk (folk.rs), four test characters in three views each
    if let Ok(dir) = std::env::var("FOLK") {
        use people::folk::{folk, Kit};
        let ev = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        for (name, kit) in [("monk", Kit::Monk), ("white-mage", Kit::WhiteMage), ("bard", Kit::Bard), ("fighter", Kit::Fighter)] {
            for (view, yaw) in [("front", 0.0f32), ("three", 0.6), ("side", 1.5708)] {
                let mut pose = people::Pose::default();
                pose.turn[people::PELVIS][2] = yaw;
                
                let t = std::time::Instant::now();
                let fig = folk(kit, &pose);
                let (rgba, w, h) = grow::preview(&people::grounded(&fig, 56, 56, 70).0, 1, [70, 120, 60]);
                eprintln!("{name} {view} {:?}", t.elapsed());
                susuki::render::write_png(Path::new(&format!("{dir}/{name}-{view}.png")), &rgba, w as u32, h as u32).expect("write preview");
            }
        }
        return;
    }
    // FACES=dir: each head and face design on two women and two men, one small png each (tools compose a sheet)
    if let Ok(dir) = std::env::var("FACES") {
        let who = [("monk", people::MONK, false), ("white-mage", people::WHITE_MAGE, false), ("bard", people::BARD, true), ("fighter", people::FIGHTER, true)];
        for (d, name) in people::DESIGNS.iter().enumerate() {
            for (class, look, male) in &who {
                people::set_design(d as u8, *male);
                let ev = |k: &str, v: f32| std::env::var(k).ok().and_then(|x| x.parse().ok()).unwrap_or(v);
                let wide = people::Build { xy: ev("WIDE_XY", people::WIDE.xy), ..people::WIDE };
                people::set_wide_head(ev("WIDE_HEAD", 1.2));
                people::set_chin(std::env::var("CHIN").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0));
                let mut pose = people::Pose::default();
                let f = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                pose.turn[people::HEAD] = [f("TILT"), 0.0, f("YAW")];
                let (rgba, w, h) = grow::preview(&people::grounded(&people::person(look, &pose, if d == 15 { &people::SLIM } else if d == 16 { &wide } else { &people::MID }), 56, 56, 62).0, 1, [70, 120, 60]);
                susuki::render::write_png(Path::new(&format!("{dir}/{d}-{name}-{class}.png")), &rgba, w as u32, h as u32).expect("write preview");
            }
        }
        return;
    }
    // PEOPLE=file.png: every class standing idle, as the game shows them, side by side, then exit
    if let Ok(path) = std::env::var("PEOPLE") {
        let classes = [("fighter", people::FIGHTER), ("thief", people::THIEF), ("white-mage", people::WHITE_MAGE), ("black-mage", people::BLACK_MAGE), ("green-mage", people::GREEN_MAGE), ("smith2", people::SMITH), ("monk", people::MONK), ("sage", people::SAGE), ("red-mage", people::RED_MAGE), ("bard", people::BARD)];
        let shown: Vec<_> = classes.iter().map(|(name, look)| grow::preview(&people::grounded(&people::person(look, &people::stance(name, 0), &people::MID), 56, 56, 62).0, 4, [70, 120, 60])).collect();
        let (w, h) = (shown.iter().map(|s| s.1).sum::<usize>(), shown.iter().map(|s| s.2).max().unwrap_or(1));
        let mut px = vec![0u8; w * h * 4];
        let mut x0 = 0;
        for (rgba, sw, sh) in &shown {
            for y in 0..*sh {
                let at = (y * w + x0) * 4;
                px[at..at + sw * 4].copy_from_slice(&rgba[y * sw * 4..(y + 1) * sw * 4]);
            }
            x0 += sw;
        }
        susuki::render::write_png(Path::new(&path), &px, w as u32, h as u32).expect("write preview");
        return;
    }
    if let Ok(v) = std::env::var("SKELETON") {
        let (who, list) = v.split_once(':').unwrap_or(("monk-kata", &v));
        let classes = [("fighter", people::FIGHTER), ("thief", people::THIEF), ("white-mage", people::WHITE_MAGE), ("black-mage", people::BLACK_MAGE), ("green-mage", people::GREEN_MAGE), ("smith", people::SMITH), ("monk", people::MONK), ("sage", people::SAGE), ("red-mage", people::RED_MAGE), ("bard", people::BARD)];
        for k in list.split(',').filter_map(|x| x.parse::<usize>().ok()) {
            let (look, pose) = match who {
                "monk-kata" => (people::MONK, people::monk_kata(k)),
                "red-kata" => (people::RED_MAGE, people::red_kata(k)),
                "mage-cast" => (people::BLACK_MAGE, people::cast_kata(k, true)),
                "bless-cast" => (people::WHITE_MAGE, people::bless_kata(k)),
                _ => (classes.iter().find(|c| c.0 == who).expect("no such class").1, people::stance(if who == "smith" { "smith2" } else { who }, k)),
            };
            let fig = people::person(&look, &pose, &people::MID);
            println!("frame {k}");
            for (a, b) in &fig.bones {
                println!("{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}", a[0], a[1], a[2], b[0], b[1], b[2]);
            }
        }
        return;
    }
    let mut out = Vec::new();
    // TREES=file.png: only the trees, as the game shows them, side by side (with a 52 px post: an adult), then exit
    let trees_only = std::env::var("TREES").ok();
    let mut shown: Vec<(Vec<u8>, usize, usize)> = Vec::new();
    let (k, across) = grow::TREE_SCALE;
    let stout = across / k;
    for (n, sp) in species().iter().enumerate() {
        let side = (64.0 * k) as usize;
        let mut g = Grove::new([side, side, (56.0 * k) as usize], 2.0 * k);
        g.plant(sp.scaled(k, stout), [side as f32 * 0.5, side as f32 * 0.5], 11 + n as u64);
        for _ in 0..sp.seasons {
            g.season();
        }
        g.widen(stout);
        let name = sp.name.replace(' ', "-");
        let sheet = draw(&g);
        if trees_only.is_some() {
            shown.push(grow::preview(&sheet, 2, [70, 120, 60]));
        } else {
            save(&name, &sheet, 0.4, Some(3.0 * across), false, &mut out);
        }
    }
    if let Some(path) = trees_only {
        let (w, h) = (shown.iter().map(|s| s.1 + 8).sum::<usize>() + 24, shown.iter().map(|s| s.2).max().unwrap_or(1));
        let mut px = vec![0u8; w * h * 4];
        for c in px.chunks_mut(4) {
            c.copy_from_slice(&[70, 120, 60, 255]);
        }
        let mut x0 = 24;
        for (rgba, sw, sh) in &shown {
            for y in 0..*sh {
                let at = ((h - sh + y) * w + x0) * 4;
                px[at..at + sw * 4].copy_from_slice(&rgba[y * sw * 4..(y + 1) * sw * 4]);
            }
            x0 += sw + 8;
        }
        for y in h.saturating_sub(52 * 2 + 40)..h - 40 {
            for x in 6..14 {
                px[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[240, 200, 220, 255]);
            }
        }
        susuki::render::write_png(Path::new(&path), &px, w as u32, h as u32).expect("write trees");
        return;
    }
    for kind in plants::Kind::ALL {
        // drawn at twice their height against the people (Heph 2026-12-17): every other slice
        let s = half_height(&plants::plant(kind, 1.0, 7));
        save(&format!("{kind:?}").to_lowercase(), &s, 0.5, None, true, &mut out);
    }
    let glow = [people::GEM, people::SHINE];
    let sheet = |p: &people::Pose| people::smith(p).sheet(30, 30, 36);
    person("smith", &[sheet(&people::Pose::default())], 8, &glow, &mut out);
    person("smith-idle", &(0..4).map(|k| sheet(&people::idle(k))).collect::<Vec<_>>(), 5, &glow, &mut out);
    person("smith-walk", &(0..8).map(|k| sheet(&people::walk(k))).collect::<Vec<_>>(), 10, &glow, &mut out);
    // the tall build (Heph 2026-12-18): the same head on a body about twice as high, with finer things on it
    let tall = |p: &people::Pose| people::smith_as(p, &people::TALL).sheet(52, 52, 68);
    person("smith-tall", &[tall(&people::Pose::default())], 8, &glow, &mut out);
    person("smith-tall-idle", &(0..4).map(|k| tall(&people::idle(k))).collect::<Vec<_>>(), 5, &glow, &mut out);
    person("smith-tall-sassy", &(0..8).map(|k| people::grounded(&people::smith_as(&people::gait(k, &people::SASSY), &people::TALL), 52, 52, 68).0).collect::<Vec<_>>(), 8, &glow, &mut out);
    person("smith-tall-timid", &(0..8).map(|k| people::grounded(&people::smith_as(&people::gait(k, &people::TIMID), &people::TALL), 52, 52, 68).0).collect::<Vec<_>>(), 14, &glow, &mut out);
    // the middle build, and a ready stance in every build
    let mid = |p: &people::Pose| people::grounded(&people::smith_as(p, &people::MID), 42, 42, 52).0;
    person("smith-mid", &[mid(&people::Pose::default())], 8, &glow, &mut out);
    person("smith-mid-sassy", &(0..8).map(|k| mid(&people::gait(k, &people::SASSY))).collect::<Vec<_>>(), 8, &glow, &mut out);
    person("smith-mid-ready", &(0..6).map(|k| mid(&people::ready(k))).collect::<Vec<_>>(), 9, &glow, &mut out);
    person("smith-ready", &(0..6).map(|k| people::grounded(&people::smith(&people::ready(k)), 30, 30, 36).0).collect::<Vec<_>>(), 9, &glow, &mut out);
    person("smith-tall-ready", &(0..6).map(|k| people::grounded(&people::smith_as(&people::ready(k), &people::TALL), 52, 52, 68).0).collect::<Vec<_>>(), 9, &glow, &mut out);
    person("smith-mid-swing", &(0..10).map(|k| people::grounded(&people::smith_as(&people::swing(k), &people::MID), 52, 52, 60).0).collect::<Vec<_>>(), 12, &glow, &mut out);
    // a candidate for every guild (Heph 2026-12-18), on the middle build: idle, and the ready stance
    for (name, look) in [("fighter", people::FIGHTER), ("thief", people::THIEF), ("white-mage", people::WHITE_MAGE), ("black-mage", people::BLACK_MAGE), ("green-mage", people::GREEN_MAGE), ("smith2", people::SMITH), ("monk", people::MONK), ("sage", people::SAGE), ("red-mage", people::RED_MAGE), ("bard", people::BARD)] {
        // (the rebuilt folk are bigger: the kata's sheet size)
        let (kw, kh, kc) = people::KATA_SHEET;
        let s = |p: &people::Pose| people::grounded(&people::person(&look, p, &people::MID), kw, kh, kc).0;
        let stance_of = name.trim_end_matches("-gold");
        person(&format!("cast-{name}"), &(0..people::stance_frames(stance_of)).map(|k| s(&people::stance(stance_of, k))).collect::<Vec<_>>(), people::STANCE_FPS, &glow, &mut out);
    }
    // the Monk's kata, her braids and sashes left off (the game hangs them as spring chains of links)
    let (kw, kh, kc) = people::KATA_SHEET;
    person("monk-kata", &(0..people::KATA_FRAMES).map(|k| people::grounded(&people::person(&people::MONK, &people::monk_kata(k), &people::MID), kw, kh, kc).0).collect::<Vec<_>>(), people::KATA_FPS as u32, &glow, &mut out);
    for k in 0..people::BRAID.len() {
        person(&format!("monk-braid-{k}"), &[people::link(true, k)], 8, &[], &mut out);
        out.last_mut().unwrap()["shadowSlice"] = json!(1000);
    }
    for k in 0..people::SASH.len() {
        person(&format!("monk-sash-{k}"), &[people::link(false, k)], 8, &[], &mut out);
        out.last_mut().unwrap()["shadowSlice"] = json!(1000);
    }
    // the Black Mage's casting, his long hair left off (hung as spring chains); one set of frames per spell, since
    // his robe reacts differently
    let (cw, ch, cc) = people::CAST_SHEET;
    for (name, fire) in [("mage-cast-bolt", false), ("mage-cast-fire", true)] {
        person(name, &(0..people::CAST_FRAMES).map(|k| people::grounded(&people::person(&people::BLACK_MAGE, &people::cast_kata(k, fire), &people::MID), cw, ch, cc).0).collect::<Vec<_>>(), people::CAST_FPS as u32, &glow, &mut out);
    }
    for k in 0..people::MAGE_LOCK.len() {
        person(&format!("mage-lock-{k}"), &[people::mage_lock(k)], 8, &[], &mut out);
        out.last_mut().unwrap()["shadowSlice"] = json!(1000);
    }
    person("bless-cast", &(0..people::CAST_FRAMES).map(|k| people::grounded(&people::person(&people::WHITE_MAGE, &people::bless_kata(k), &people::MID), cw, ch, cc).0).collect::<Vec<_>>(), people::CAST_FPS as u32, &glow, &mut out);
    for k in 0..people::BLESS_BRAID.len() {
        person(&format!("bless-braid-{k}"), &[people::bless_link(k)], 8, &[], &mut out);
        out.last_mut().unwrap()["shadowSlice"] = json!(1000);
    }
    spell_fx(&mut out);
    boulders(&mut out);
    // the Monk's idle with braids and sashes left off, for the spring chains
    let n = people::stance_frames("monk");
    // walks for the playable meadow (Heph 2026-12-18: "a character selector, a virtual joypad, and some action buttons")
    for (name, look, bearing) in [("black-mage", &people::BLACK_MAGE, &people::CALM), ("white-mage", &people::WHITE_MAGE, &people::CALM), ("red-mage", &people::RED_MAGE, &people::STOMP), ("fighter", &people::FIGHTER, &people::CALM)] {
        person(&format!("{name}-walk"), &(0..8).map(|k| people::grounded(&people::person(look, &people::Pose { tail: true, ..people::gait(k, bearing) }, &people::MID), kw, kh, kc).0).collect::<Vec<_>>(), 8, &glow, &mut out);
    }
    person("monk-walk", &(0..8).map(|k| people::grounded(&people::person(&people::MONK, &people::gait(k, &people::GRACE), &people::MID), kw, kh, kc).0).collect::<Vec<_>>(), 8, &glow, &mut out);
    person("monk-idle", &(0..n).map(|k| people::grounded(&people::person(&people::MONK, &people::Pose { tail: false, ..people::stance("monk", k) }, &people::MID), kw, kh, kc).0).collect::<Vec<_>>(), people::STANCE_FPS, &glow, &mut out);
    person("red-kata", &(0..people::RED_FRAMES).map(|k| people::grounded(&people::person(&people::RED_MAGE, &people::red_kata(k), &people::MID), 60, 60, 66).0).collect::<Vec<_>>(), people::RED_FPS as u32, &glow, &mut out);
    person("pet-eagle", &(0..4).map(|k| people::eagle(k).sheet_at(40, 28, 20, 2)).collect::<Vec<_>>(), 8, &[], &mut out);
    out.last_mut().unwrap()["shadowSlice"] = json!(1000);
    person("smith-mid-smash", &(0..10).map(|k| people::grounded(&people::smith_as(&people::smash(k), &people::MID), 60, 60, 64).0).collect::<Vec<_>>(), 12, &glow, &mut out);
    person("smith-mid-sweep", &(0..10).map(|k| people::grounded(&people::smith_as(&people::sweep(k), &people::MID), 60, 60, 64).0).collect::<Vec<_>>(), 12, &glow, &mut out);
    // bearings (Heph 2026-12-18: heart): the same walk carried with sass, or timidly
    person("smith-sassy", &(0..8).map(|k| people::grounded(&people::smith(&people::gait(k, &people::SASSY)), 30, 30, 36).0).collect::<Vec<_>>(), 8, &glow, &mut out);
    person("smith-timid", &(0..8).map(|k| people::grounded(&people::smith(&people::gait(k, &people::TIMID)), 30, 30, 36).0).collect::<Vec<_>>(), 14, &glow, &mut out);
    if let Ok(v) = std::env::var("BEARING_TRY") {
        // tuning: frames 0, 2, 4, 6 of a bearing's gait as stills try-0..3
        let b = if v == "timid" { people::TIMID } else { people::SASSY };
        for n in 0..4 {
            person(&format!("try-{n}"), &[sheet(&people::gait(n * 2, &b))], 8, &glow, &mut out);
        }
    }
    if let Ok(v) = std::env::var("CLUTCH_TRY") {
        // tuning: up to 4 tool turns "p r y;p r y;..." as stills of the timid gait's frame 0
        for (n, t) in v.split(';').enumerate() {
            let t: Vec<f32> = t.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            let mut pose = people::gait(0, &people::TIMID);
            pose.turn[people::TOOL] = [t[0], t[1], t[2]];
            if t.len() >= 7 {
                // upper pitch, upper roll (right; mirrored left), lower pitch, lower yaw
                pose.turn[people::UPPER_R] = [t[3], t[4], 0.0];
                pose.turn[people::UPPER_L] = [t[3], -t[4], 0.0];
                pose.turn[people::LOWER_R] = [t[5], 0.0, -t[6]];
                pose.turn[people::LOWER_L] = [t[5], 0.0, t[6]];
            }
            person(&format!("try-{n}"), &[sheet(&pose)], 8, &glow, &mut out);
        }
    }
    for k in 0..people::LOCKS.len() {
        person(&format!("lock-{k}"), &[people::lock(k)], 8, &[], &mut out);
        // hung in the air: no ground blob (it would lie loose beside her; the sun's shadow map still catches it)
        out.last_mut().unwrap()["shadowSlice"] = json!(1000);
    }
    // twice as fine (Heph 2026-12-18: try 2x before deciding the world's pixel density)
    person("smith-2x", &[people::smith(&people::Pose::default()).sheet_at(60, 60, 72, 2)], 8, &glow, &mut out);
    person("smith-2x-idle", &(0..4).map(|k| people::smith(&people::idle(k)).sheet_at(60, 60, 72, 2)).collect::<Vec<_>>(), 5, &glow, &mut out);
    // a cavern shard's rock, in chunks; and, with BIGCAVE=n (px across), a big one with several halls
    let mut rocks = vec![("cave", cave::Cave::new(42))];
    if let Some(n) = std::env::var("BIGCAVE").ok().and_then(|v| v.parse::<usize>().ok()) {
        let halls = std::env::var("BIGCAVE_HALLS").ok().and_then(|v| v.parse().ok()).unwrap_or(5);
        let t = std::time::Instant::now();
        let big = cave::Cave::big(7, n, halls);
        println!("big cave: {n} px, {} halls, {} hall cells, {} skylights, made in {:.1} s", big.halls.len(), big.hall_cells, big.skylights.len(), t.elapsed().as_secs_f32());
        rocks.push(("bigcave", big));
    }
    for (name, rock) in &rocks {
    let mut chunks = 0;
    for cy in 0..rock.n / cave::CHUNK {
        for cx in 0..rock.n / cave::CHUNK {
            let Some(s) = rock.chunk(cx, cy, 42) else { continue };
            let id = format!("{name}-{cx}-{cy}");
            let file = format!("sheets/{id}.png");
            let (w, h) = ((s.w * s.count) as u32, s.h as u32);
            susuki::render::write_png(&Path::new(DIR).join(&file), &s.rgba, w, h).expect("write sheet");
            susuki::render::write_png(&Path::new(DIR).join(format!("sheets/{id}.n.png")), &s.normals, w, h).expect("write normals");
            out.push(json!({
                "id": id, "name": format!("Cave rock {cx},{cy}"), "w": s.w, "h": s.h, "count": s.count,
                "view": 96, "pos": [48, 80], "shadowSlice": 0, "lightScale": 1,
                "maxSpacing": 1.5, "loop": 0, "fps": 8, "rate": 120, "bob": null, "parts": [],
                "paints": [{"name": "Rock", "emissive": [], "blink": [], "frames": [file], "parts": []}],
            }));
            chunks += 1;
        }
    }
    println!("{name}: {} hall cells, {chunks} chunks", rock.hall_cells);
    }
    // a real shard from genesis (genesis --export SEED), if one was written
    let shard_path = std::env::var("SHARD").unwrap_or_else(|_| "out/shard-7.bin".into());
    land::Land::register_ramps();
    if let (Ok(l), true) = (land::Land::load(&shard_path), std::env::var("SHARD_CHUNKS").is_ok()) {
        let t = std::time::Instant::now();
        let years = std::env::var("ECO_YEARS").ok().and_then(|y| y.parse().ok()).unwrap_or(80);
        let eco = ecology::grow(&l, years);
        println!("ecology {years} years: {} trees standing ({} took, {} died), {} small plants, {:.2} s", eco.trees.len(), eco.born, eco.died, eco.herbs.len(), t.elapsed().as_secs_f32());
        let world = l.world();
        let (cols, rows) = ((world[0] as usize).div_ceil(land::CHUNK), (world[1] as usize).div_ceil(land::CHUNK));
        let mut chunks = 0;
        let mut texels = 0usize;
        for cy in 0..rows {
            for cx in 0..cols {
                let Some(s) = l.chunk(cx, cy, Some(&eco.floor_light)) else { continue };
                let id = format!("shard-{cx}-{cy}");
                let file = format!("sheets/{id}.png");
                let (w, h) = ((s.w * s.count) as u32, s.h as u32);
                texels += s.rgba.chunks(4).filter(|p| p[3] > 0).count();
                susuki::render::write_png(&Path::new(DIR).join(&file), &s.rgba, w, h).expect("write sheet");
                susuki::render::write_png(&Path::new(DIR).join(format!("sheets/{id}.n.png")), &s.normals, w, h).expect("write normals");
                out.push(json!({
                    "id": id, "name": format!("Shard ground {cx},{cy}"), "w": s.w, "h": s.h, "count": s.count,
                    "view": 128, "pos": [64, 100], "shadowSlice": 0, "lightScale": 1,
                    "maxSpacing": 1.5, "loop": 0, "fps": 8, "rate": 120, "bob": null, "parts": [],
                    "paints": [{"name": "Ground", "emissive": [], "blink": [], "frames": [file], "parts": []}],
                }));
                chunks += 1;
            }
        }
        println!("shard {} ({shard_path}): {chunks} chunks, {texels} texels set, {:.1} s", l.seed, t.elapsed().as_secs_f32());
    }
    // the ramps, one a row
    let ramps = grow::ramps();
    let mut px = Vec::new();
    for r in &ramps {
        for c in r {
            px.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    susuki::render::write_png(&Path::new(DIR).join("ramps.png"), &px, 4, ramps.len() as u32).expect("write ramps");
    // objects.json: replace any earlier grown objects
    let path = Path::new(DIR).join("objects.json");
    let mut m: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("objects.json")).expect("parse");
    let objects = m["objects"].as_array_mut().expect("objects");
    bugs(&mut out);
    objects.retain(|o| { let id = o["id"].as_str().unwrap_or(""); !id.starts_with("grown-") && !id.starts_with("cave-") && !id.starts_with("bigcave-") && !id.starts_with("shard-") && !id.starts_with("bug-") && !id.starts_with("person-") && !id.starts_with("fx-") });
    let ids: Vec<String> = out.iter().map(|o| o["id"].as_str().unwrap().to_string()).collect();
    objects.extend(out);
    std::fs::write(&path, serde_json::to_string(&m).expect("json")).expect("write objects.json");
    println!("{} objects ({}), {} ramps", ids.len(), ids.join(", "), ramps.len());
}
