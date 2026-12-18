//! Loads what `tools/export.js` writes: `objects.json` and the slice sheets, and packs every slice into one atlas.
//!
//! A sheet is one row of equal slices, ground slice on the left. Most of a slice is empty, so each slice is trimmed
//! to the rectangle its pixels cover and only that rectangle goes into the atlas and, later, onto the screen.
//!
//! The atlas alpha channel says what a pixel is: 0 empty, 255 plain, otherwise `2 + lamp + 2 * blink`, where `lamp` is 1
//! for a colour that glows and `blink` is 1 + the index of the blinking lamp it belongs to (0 for none).

use crate::sprites::{self, SpriteSet};
use serde::Deserialize;
use crate::files;
use std::{io::Cursor, path::Path};

pub const ATLAS_W: u32 = 8192;
pub const MAX_BLINKS: usize = 64;

#[derive(Deserialize)]
struct ManifestJson {
    refs: Vec<RefView>,
    background: [u8; 3],
    objects: Vec<ObjectJson>,
}

/// One view the JavaScript renderer was asked to draw, for comparing.
#[derive(Deserialize, Clone, Copy)]
pub struct RefView {
    pub turn: f32,
    pub t: f32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ObjectJson {
    id: String,
    w: u32,
    h: u32,
    count: u32,
    view: u32,
    pos: [f32; 2],
    shadow_slice: u32,
    light_scale: u32,
    /// Optional: drawn as a veil (see `ObjectDef::veil`).
    #[serde(default)]
    veil: bool,
    #[serde(rename = "loop")]
    loop_secs: f32,
    fps: f32,
    rate: f32,
    bob: Option<Vec<f32>>,
    /// Optional: the object this one is a redrawn size of, and how many times its size.
    #[serde(default)]
    of: Option<String>,
    #[serde(default)]
    size: Option<f32>,
    /// Optional: how much the object bends in the wind, 0..1.
    #[serde(default)]
    sway: f32,
    /// Optional: what cannot be walked through, in px round the pivot: a radius, or `[halfWidth, halfDepth]`.
    #[serde(default)]
    solid: Option<SolidJson>,
    parts: Vec<PartJson>,
    paints: Vec<PaintJson>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SolidJson {
    Round(f32),
    Box([f32; 2]),
}

/// The part of an object nothing can walk through, measured from its pivot, as tools/export.js writes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Solid {
    /// A round trunk or base of this radius in px.
    Round(f32),
    /// A box: half its width (along the slices' x) and half its depth (along their y), in px. It turns with the object.
    Box([f32; 2]),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PartJson {
    w: u32,
    h: u32,
    count: u32,
    at: [f32; 2],
    z: i32,
    fps: f32,
    turn: Option<Vec<f32>>,
    move_x: Option<Vec<f32>>,
    move_y: Option<Vec<f32>>,
    lift: Option<Vec<f32>>,
}

#[derive(Deserialize)]
struct PaintJson {
    emissive: Vec<[u8; 3]>,
    blink: Vec<BlinkJson>,
    frames: Vec<String>,
    parts: Vec<Vec<String>>,
}

#[derive(Deserialize)]
struct BlinkJson {
    c: [u8; 3],
    off: [u8; 3],
    period: f32,
    on: f32,
    phase: f32,
}

/// Where one trimmed slice sits in the atlas. `w == 0` means the slice has no pixels.
#[derive(Clone, Copy, Default)]
pub struct Slice {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    /// Top-left of the trimmed rectangle, measured from the slice's pivot (its centre).
    pub ox: i16,
    pub oy: i16,
}

impl Sheet {
    /// Whether it is a thing that glows (most of it, or a good patch of it), not one with a glint in its eye.
    pub fn glows(&self) -> bool {
        let n = self.glow[3];
        n >= 6.0 || n >= 1.0 && n >= self.fill.iter().map(|&f| f as f32).sum::<f32>() * 0.3
    }
}

/// The slices of one sheet, bottom first.
pub struct Sheet {
    pub slices: Vec<Slice>,
    /// Its pixels that glow (the paint's emissive colours): their r, g, b summed (0..255 each), and how many.
    pub glow: [f32; 4],
    /// How many pixels each slice has, bottom first.
    pub fill: Vec<u16>,
}

#[allow(dead_code)]
pub struct Part {
    pub w: u32,
    pub h: u32,
    pub count: u32,
    pub at: [f32; 2],
    pub z: i32,
    pub fps: f32,
    pub turn: Option<Vec<f32>>,
    pub move_x: Option<Vec<f32>>,
    pub move_y: Option<Vec<f32>>,
    pub lift: Option<Vec<f32>>,
}

pub struct Paint {
    /// Body sheets, one per animation frame.
    pub frames: Vec<Sheet>,
    /// For each part, its sheets, one per animation frame.
    pub parts: Vec<Vec<Sheet>>,
    /// Index of this paint's first blinking lamp in `Assets::blinks`.
    pub blink_base: u32,
}

pub struct ObjectDef {
    pub id: String,
    /// The object this is a size of: its own id unless the exporter redrew it from another (`maple@2` is of `maple`).
    pub of: String,
    /// How many times the size of `of` it is drawn: 1 for an object as its page gives it.
    pub size: f32,
    pub w: u32,
    pub h: u32,
    pub count: u32,
    pub view: u32,
    pub pos: [f32; 2],
    pub shadow_slice: u32,
    /// Drawn with every other pixel left out, in a pattern that differs from one of these to the next: a body
    /// of them (flame, smoke, water: a live volume's cells) is see-through where it is thin and solid where
    /// many overlap.
    pub veil: bool,
    pub light_scale: u32,
    pub loop_secs: f32,
    pub fps: f32,
    pub rate: f32,
    pub bob: Option<Vec<f32>>,
    /// How much the object bends in the wind and away from pushers: 0 not at all (the default), 1 fully.
    pub sway: f32,
    /// The part nothing can walk through, when objects.json gives one: `"solid": 3` is a circle of radius 3,
    /// `"solid": [16, 2]` a box 32 wide and 4 deep. `collide::World::from_scene` makes the shapes.
    pub solid: Option<Solid>,
    pub parts: Vec<Part>,
    pub paints: Vec<Paint>,
    /// Furthest any pixel can be from the pivot, in px, with the parts in any position.
    pub radius: f32,
    /// Slices from the ground to the top of the tallest part.
    pub top: u32,
}

impl ObjectDef {
    /// A box round the pixels of the lowest slice that has any: a stand-in `solid` for an object whose art gives
    /// none (`Object::solid` takes it).
    pub fn footprint(&self) -> Solid {
        let ground = self.paints.first().and_then(|p| p.frames.first()).and_then(|f| f.slices.iter().find(|s| s.w > 0));
        match ground {
            Some(s) => {
                let far = |o: i16, n: u16| (o as f32).abs().max((o as f32 + n as f32).abs());
                Solid::Box([far(s.ox, s.w), far(s.oy, s.h)])
            }
            None => Solid::Box([self.w as f32 * 0.5, self.h as f32 * 0.5]),
        }
    }

    /// A sampled motion curve at time `t`, blended between samples.
    pub fn curve(&self, v: &Option<Vec<f32>>, t: f32) -> f32 {
        let Some(v) = v else { return 0.0 };
        let x = t.rem_euclid(self.loop_secs) * self.rate;
        let i = (x.floor() as usize).min(v.len() - 2);
        let f = x - i as f32;
        v[i] + (v[i + 1] - v[i]) * f
    }

    /// A sampled motion curve at time `t` that jumps from value to value (whole slices of lift).
    pub fn step(&self, v: &Option<Vec<f32>>, t: f32) -> f32 {
        let Some(v) = v else { return 0.0 };
        let x = t.rem_euclid(self.loop_secs) * self.rate + 1e-3;
        v[(x.floor() as usize).min(v.len() - 1)]
    }
}

#[derive(Clone, Copy)]
pub struct Blink {
    pub off: [u8; 3],
    pub period: f32,
    pub on: f32,
    pub phase: f32,
}

pub struct Assets {
    pub defs: Vec<ObjectDef>,
    pub refs: Vec<RefView>,
    pub background: [u8; 3],
    pub atlas: Vec<u8>,
    pub atlas_h: u32,
    /// Lit-by-normal data, laid out like `atlas`: for a slice pixel whose sheet has a `<name>.n.png` beside it,
    /// r, g = its surface normal (octahedral, 0..255 for -1..1, in the sheet's x right, y down, z up), b = which ramp
    /// in `ramps` colours it (1-based), a = a bias on how lit it is (128 none; 0 means the pixel has no normal and is
    /// lit the old way, from its height).
    pub normals: Vec<u8>,
    /// Colour ramps, darkest first, from `ramps.png` (4 px wide, one ramp a row). A pixel with a normal is drawn in
    /// the band of its ramp that the light picks, so dynamic light keeps the painted, hue-shifted cel bands.
    pub ramps: Vec<[[u8; 3]; 4]>,
    pub blinks: Vec<Blink>,
    pub slice_count: usize,
    /// Flat sprite sheets; none at all when there is no sprites folder.
    pub sprites: SpriteSet,
}

static LOOKED: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
/// Every id `Assets::def` has been asked for so far.
pub fn looked_up() -> Vec<String> {
    LOOKED.lock().map(|s| s.iter().cloned().collect()).unwrap_or_default()
}

impl Assets {
    pub fn def(&self, id: &str) -> Option<usize> {
        if let Ok(mut seen) = LOOKED.lock() {
            if !seen.contains(id) {
                seen.insert(id.to_string());
            }
        }
        self.defs.iter().position(|d| d.id == id)
    }

    /// The object `def` at about `want` times its drawn size: whichever of the sizes the exporter redrew it at
    /// (itself among them) is nearest. Drawing that one at `Object::scale` 1 keeps every pixel on screen one size,
    /// which scaling an object when it is drawn does not.
    pub fn sized(&self, def: usize, want: f32) -> usize {
        let of = &self.defs[def].of;
        let mut best = (def, f32::MAX);
        for (n, d) in self.defs.iter().enumerate().filter(|(_, d)| &d.of == of) {
            let off = (d.size - want).abs();
            if off < best.1 {
                best = (n, off);
            }
        }
        best.0
    }
}

pub fn read_png(path: &Path) -> Result<(Vec<u8>, u32, u32), String> {
    let mut reader = png::Decoder::new(Cursor::new(files::read(path)?)).read_info().map_err(|e| format!("{}: {e}", path.display()))?;
    let (w, h) = (reader.info().width, reader.info().height);
    if reader.info().color_type != png::ColorType::Rgba || reader.info().bit_depth != png::BitDepth::Eight {
        return Err(format!("{}: expected an 8-bit RGBA sheet", path.display()));
    }
    let mut buf = vec![0u8; (w * h * 4) as usize];
    reader.next_frame(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((buf, w, h))
}

/// Shelf packer: rectangles go left to right, a new row starts when one does not fit.
struct Packer {
    data: Vec<u8>,
    normals: Vec<u8>,
    x: u32,
    y: u32,
    row: u32,
}

impl Packer {
    fn place(&mut self, w: u32, h: u32) -> (u32, u32) {
        if self.x + w > ATLAS_W {
            self.x = 0;
            self.y += self.row;
            self.row = 0;
        }
        let at = (self.x, self.y);
        self.x += w;
        self.row = self.row.max(h);
        let need = ((self.y + self.row) * ATLAS_W * 4) as usize;
        if self.data.len() < need {
            self.data.resize(need, 0);
            self.normals.resize(need, 0);
        }
        at
    }
}

/// Trims every slice of a sheet and copies it into the atlas, marking lamp and blink pixels in the alpha channel.
fn pack_sheet(
    packer: &mut Packer, dir: &Path, name: &str, w: u32, h: u32, count: u32, emissive: &[[u8; 3]], blink: &[BlinkJson],
) -> Result<(Sheet, f32), String> {
    let (px, sw, sh) = read_png(&dir.join(name))?;
    if sw != w * count || sh != h {
        return Err(format!("{name}: sheet is {sw} x {sh}, expected {} x {h}", w * count));
    }
    // a normal sheet beside it, the same size: the pixels are lit by their normals
    let normal_name = name.strip_suffix(".png").map(|n| format!("{n}.n.png"));
    let normals = match normal_name.map(|n| dir.join(n)).filter(|p| files::is_file(p)) {
        Some(path) => {
            let (np, nw, nh) = read_png(&path)?;
            if nw != sw || nh != sh {
                return Err(format!("{}: normal sheet is {nw} x {nh}, expected {sw} x {sh}", path.display()));
            }
            Some(np)
        }
        None => None,
    };
    let (hw, hh) = ((w / 2) as i32, (h / 2) as i32);
    let mut slices = Vec::with_capacity(count as usize);
    let mut reach = 0f32;
    let mut glow = [0f32; 4];
    let mut fill = Vec::with_capacity(count as usize);
    for z in 0..count {
        let mut filled = 0u32;
        let at = |x: u32, y: u32| ((y * sw + z * w + x) * 4) as usize;
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for y in 0..h {
            for x in 0..w {
                if px[at(x, y) + 3] != 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
        if x1 == 0 {
            slices.push(Slice::default());
            fill.push(0);
            continue;
        }
        let (bw, bh) = (x1 - x0, y1 - y0);
        let (ax, ay) = packer.place(bw, bh);
        for y in 0..bh {
            for x in 0..bw {
                let s = at(x0 + x, y0 + y);
                if px[s + 3] == 0 {
                    continue;
                }
                let c = [px[s], px[s + 1], px[s + 2]];
                let lamp = emissive.contains(&c) as u8;
                filled += 1;
                if lamp != 0 {
                    glow = [glow[0] + c[0] as f32, glow[1] + c[1] as f32, glow[2] + c[2] as f32, glow[3] + 1.0];
                }
                let b = blink.iter().position(|b| b.c == c).map_or(0, |i| i as u8 + 1);
                let d = (((ay + y) * ATLAS_W + ax + x) * 4) as usize;
                packer.data[d..d + 3].copy_from_slice(&c);
                packer.data[d + 3] = if lamp == 0 && b == 0 { 255 } else { 2 + lamp + 2 * b };
                if let Some(np) = &normals {
                    packer.normals[d..d + 4].copy_from_slice(&np[s..s + 4]);
                }
            }
        }
        for (cx, cy) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
            let (dx, dy) = (cx as f32 - hw as f32, cy as f32 - hh as f32);
            reach = reach.max((dx * dx + dy * dy).sqrt());
        }
        fill.push(filled.min(65535) as u16);
        slices.push(Slice { x: ax as u16, y: ay as u16, w: bw as u16, h: bh as u16, ox: (x0 as i32 - hw) as i16, oy: (y0 as i32 - hh) as i16 });
    }
    Ok((Sheet { slices, glow, fill }, reach))
}

/// Loads the objects from `dir` and the flat sprites from `sprites` (a folder holding a `sprites.json`), or from
/// `dir/sprites` if that exists when no folder is named. No sprites is not an error.
pub fn load(dir: &Path, sprites: Option<&Path>) -> Result<Assets, String> {
    let text = files::read_text(&dir.join("objects.json"))
        .map_err(|e| format!("{e}. The assets folder is rebuilt with tools/export.js and tools/make-sprites.js: see the README."))?;
    let manifest: ManifestJson = serde_json::from_str(&text).map_err(|e| format!("objects.json: {e}"))?;
    let mut packer = Packer { data: Vec::new(), normals: Vec::new(), x: 0, y: 0, row: 0 };
    let mut blinks = Vec::new();
    let mut defs = Vec::new();
    let mut slice_count = 0;

    for o in manifest.objects {
        let mut paints = Vec::new();
        let mut radius = 0f32;
        for p in &o.paints {
            let blink_base = blinks.len() as u32;
            blinks.extend(p.blink.iter().map(|b| Blink { off: b.off, period: b.period, on: b.on, phase: b.phase }));
            let mut frames = Vec::new();
            for name in &p.frames {
                let (sheet, reach) = pack_sheet(&mut packer, dir, name, o.w, o.h, o.count, &p.emissive, &p.blink)?;
                radius = radius.max(reach);
                slice_count += sheet.slices.len();
                frames.push(sheet);
            }
            let mut parts = Vec::new();
            for (n, names) in p.parts.iter().enumerate() {
                let part = o.parts.get(n).ok_or_else(|| format!("{}: paint has more part sheets than parts", o.id))?;
                let mut sheets = Vec::new();
                for name in names {
                    let (sheet, reach) = pack_sheet(&mut packer, dir, name, part.w, part.h, part.count, &p.emissive, &p.blink)?;
                    // a part can sit anywhere its motion takes it: allow for the pivot offset plus a few px of travel
                    let (dx, dy) = (part.at[0] + 0.5 - (o.w / 2) as f32, part.at[1] + 0.5 - (o.h / 2) as f32);
                    radius = radius.max(reach + (dx * dx + dy * dy).sqrt() + 8.0);
                    slice_count += sheet.slices.len();
                    sheets.push(sheet);
                }
                parts.push(sheets);
            }
            paints.push(Paint { frames, parts, blink_base });
        }
        let top = o.parts.iter().map(|p| (p.z + p.count as i32 + 1).max(0) as u32).max().unwrap_or(0).max(o.count);
        defs.push(ObjectDef {
            of: o.of.unwrap_or_else(|| o.id.clone()),
            size: o.size.filter(|s| *s > 0.0 && s.is_finite()).unwrap_or(1.0),
            id: o.id,
            w: o.w,
            h: o.h,
            count: o.count,
            view: o.view,
            pos: o.pos,
            shadow_slice: o.shadow_slice,
            veil: o.veil,
            light_scale: o.light_scale.clamp(1, 3),
            loop_secs: o.loop_secs.max(1e-3),
            fps: o.fps,
            rate: o.rate,
            bob: o.bob,
            sway: if o.sway.is_finite() { o.sway.clamp(0.0, 1.0) } else { 0.0 },
            // a size that is not a positive number is no solid at all
            solid: match o.solid {
                Some(SolidJson::Round(r)) if r > 0.0 && r.is_finite() => Some(Solid::Round(r)),
                Some(SolidJson::Box(b)) if b.iter().all(|v| *v > 0.0 && v.is_finite()) => Some(Solid::Box(b)),
                _ => None,
            },
            parts: o
                .parts
                .into_iter()
                .map(|p| Part { w: p.w, h: p.h, count: p.count, at: p.at, z: p.z, fps: p.fps, turn: p.turn, move_x: p.move_x, move_y: p.move_y, lift: p.lift })
                .collect(),
            paints,
            radius: radius + 2.0,
            top,
        });
    }
    if blinks.len() > MAX_BLINKS {
        return Err(format!("{} blinking lamps, the shader has room for {MAX_BLINKS}", blinks.len()));
    }
    let atlas_h = (packer.y + packer.row).max(1);
    packer.data.resize((atlas_h * ATLAS_W * 4) as usize, 0);
    packer.normals.resize((atlas_h * ATLAS_W * 4) as usize, 0);
    let mut ramps = Vec::new();
    if files::is_file(&dir.join("ramps.png")) {
        let (rp, rw, rh) = read_png(&dir.join("ramps.png"))?;
        if rw != 4 || rh > 255 {
            return Err(format!("ramps.png is {rw} x {rh}: it must be 4 px wide and at most 255 tall"));
        }
        for y in 0..rh as usize {
            ramps.push([0, 1, 2, 3].map(|x| {
                let i = (y * 4 + x) * 4;
                [rp[i], rp[i + 1], rp[i + 2]]
            }));
        }
    }
    let sprites = match sprites {
        Some(folder) => sprites::load(folder)?,
        None if files::is_file(&dir.join("sprites/sprites.json")) => sprites::load(&dir.join("sprites"))?,
        None => SpriteSet::empty(),
    };
    Ok(Assets { defs, refs: manifest.refs, background: manifest.background, atlas: packer.data, atlas_h, normals: packer.normals, ramps, blinks, slice_count, sprites })
}
