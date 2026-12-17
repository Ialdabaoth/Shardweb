//! A UI drawn in the picture's own pixels: rectangles, bars, text in a built-in 5 x 7 font, and menus that keys, a
//! mouse or a gamepad can work. Nothing is kept between frames: a game fills a `Ui` every frame (`Play::ui`) and
//! the renderer draws its quads over the finished picture.

use bytemuck::{Pod, Zeroable};

/// One rectangle or one letter.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct UiQuad {
    /// x, y, width, height in picture px, from the top left.
    pub rect: [f32; 4],
    /// The letter's place in the font picture; width 0 for a plain rectangle.
    pub uv: [f32; 4],
    pub colour: [u8; 4],
}

/// Red, green, blue, opacity.
pub type Colour = [u8; 4];
pub const WHITE: Colour = [240, 236, 222, 255];
pub const DIM: Colour = [150, 148, 140, 255];
pub const INK: Colour = [14, 14, 20, 255];
pub const GOLD: Colour = [236, 190, 96, 255];
pub const RED: Colour = [196, 62, 54, 255];
pub const TEAL: Colour = [126, 214, 206, 255];

/// A letter is 5 px wide and 7 tall; letters stand 6 px apart and lines 9.
pub const ADVANCE: f32 = 6.0;
pub const LINE: f32 = 9.0;
/// The font picture: every letter from space to `~` in a row, each in a cell of 6 x 8 px.
pub const FONT_SIZE: (u32, u32) = (95 * 6, 8);

/// The letters from space to `~`, five columns each, the top row in the lowest bit.
const FONT: [[u8; 5]; 95] = [
    [0x00, 0x00, 0x00, 0x00, 0x00], [0x00, 0x00, 0x5F, 0x00, 0x00], [0x00, 0x07, 0x00, 0x07, 0x00], [0x14, 0x7F, 0x14, 0x7F, 0x14],
    [0x24, 0x2A, 0x7F, 0x2A, 0x12], [0x23, 0x13, 0x08, 0x64, 0x62], [0x36, 0x49, 0x55, 0x22, 0x50], [0x00, 0x05, 0x03, 0x00, 0x00],
    [0x00, 0x1C, 0x22, 0x41, 0x00], [0x00, 0x41, 0x22, 0x1C, 0x00], [0x14, 0x08, 0x3E, 0x08, 0x14], [0x08, 0x08, 0x3E, 0x08, 0x08],
    [0x00, 0x50, 0x30, 0x00, 0x00], [0x08, 0x08, 0x08, 0x08, 0x08], [0x00, 0x60, 0x60, 0x00, 0x00], [0x20, 0x10, 0x08, 0x04, 0x02],
    [0x3E, 0x51, 0x49, 0x45, 0x3E], [0x00, 0x42, 0x7F, 0x40, 0x00], [0x42, 0x61, 0x51, 0x49, 0x46], [0x21, 0x41, 0x45, 0x4B, 0x31],
    [0x18, 0x14, 0x12, 0x7F, 0x10], [0x27, 0x45, 0x45, 0x45, 0x39], [0x3C, 0x4A, 0x49, 0x49, 0x30], [0x01, 0x71, 0x09, 0x05, 0x03],
    [0x36, 0x49, 0x49, 0x49, 0x36], [0x06, 0x49, 0x49, 0x29, 0x1E], [0x00, 0x36, 0x36, 0x00, 0x00], [0x00, 0x56, 0x36, 0x00, 0x00],
    [0x08, 0x14, 0x22, 0x41, 0x00], [0x14, 0x14, 0x14, 0x14, 0x14], [0x00, 0x41, 0x22, 0x14, 0x08], [0x02, 0x01, 0x51, 0x09, 0x06],
    [0x32, 0x49, 0x79, 0x41, 0x3E], [0x7E, 0x11, 0x11, 0x11, 0x7E], [0x7F, 0x49, 0x49, 0x49, 0x36], [0x3E, 0x41, 0x41, 0x41, 0x22],
    [0x7F, 0x41, 0x41, 0x22, 0x1C], [0x7F, 0x49, 0x49, 0x49, 0x41], [0x7F, 0x09, 0x09, 0x09, 0x01], [0x3E, 0x41, 0x49, 0x49, 0x7A],
    [0x7F, 0x08, 0x08, 0x08, 0x7F], [0x00, 0x41, 0x7F, 0x41, 0x00], [0x20, 0x40, 0x41, 0x3F, 0x01], [0x7F, 0x08, 0x14, 0x22, 0x41],
    [0x7F, 0x40, 0x40, 0x40, 0x40], [0x7F, 0x02, 0x0C, 0x02, 0x7F], [0x7F, 0x04, 0x08, 0x10, 0x7F], [0x3E, 0x41, 0x41, 0x41, 0x3E],
    [0x7F, 0x09, 0x09, 0x09, 0x06], [0x3E, 0x41, 0x51, 0x21, 0x5E], [0x7F, 0x09, 0x19, 0x29, 0x46], [0x46, 0x49, 0x49, 0x49, 0x31],
    [0x01, 0x01, 0x7F, 0x01, 0x01], [0x3F, 0x40, 0x40, 0x40, 0x3F], [0x1F, 0x20, 0x40, 0x20, 0x1F], [0x3F, 0x40, 0x38, 0x40, 0x3F],
    [0x63, 0x14, 0x08, 0x14, 0x63], [0x07, 0x08, 0x70, 0x08, 0x07], [0x61, 0x51, 0x49, 0x45, 0x43], [0x00, 0x7F, 0x41, 0x41, 0x00],
    [0x02, 0x04, 0x08, 0x10, 0x20], [0x00, 0x41, 0x41, 0x7F, 0x00], [0x04, 0x02, 0x01, 0x02, 0x04], [0x40, 0x40, 0x40, 0x40, 0x40],
    [0x00, 0x01, 0x02, 0x04, 0x00], [0x20, 0x54, 0x54, 0x54, 0x78], [0x7F, 0x48, 0x44, 0x44, 0x38], [0x38, 0x44, 0x44, 0x44, 0x20],
    [0x38, 0x44, 0x44, 0x48, 0x7F], [0x38, 0x54, 0x54, 0x54, 0x18], [0x08, 0x7E, 0x09, 0x01, 0x02], [0x0C, 0x52, 0x52, 0x52, 0x3E],
    [0x7F, 0x08, 0x04, 0x04, 0x78], [0x00, 0x44, 0x7D, 0x40, 0x00], [0x20, 0x40, 0x44, 0x3D, 0x00], [0x7F, 0x10, 0x28, 0x44, 0x00],
    [0x00, 0x41, 0x7F, 0x40, 0x00], [0x7C, 0x04, 0x18, 0x04, 0x78], [0x7C, 0x08, 0x04, 0x04, 0x78], [0x38, 0x44, 0x44, 0x44, 0x38],
    [0x7C, 0x14, 0x14, 0x14, 0x08], [0x08, 0x14, 0x14, 0x18, 0x7C], [0x7C, 0x08, 0x04, 0x04, 0x08], [0x48, 0x54, 0x54, 0x54, 0x20],
    [0x04, 0x3F, 0x44, 0x40, 0x20], [0x3C, 0x40, 0x40, 0x20, 0x7C], [0x1C, 0x20, 0x40, 0x20, 0x1C], [0x3C, 0x40, 0x30, 0x40, 0x3C],
    [0x44, 0x28, 0x10, 0x28, 0x44], [0x0C, 0x50, 0x50, 0x50, 0x3C], [0x44, 0x64, 0x54, 0x4C, 0x44], [0x00, 0x08, 0x36, 0x41, 0x00],
    [0x00, 0x00, 0x7F, 0x00, 0x00], [0x00, 0x41, 0x36, 0x08, 0x00], [0x08, 0x04, 0x08, 0x10, 0x08],
];

/// The font as a picture of one byte a pixel (255 where a letter has ink), `FONT_SIZE` px.
pub fn font_picture() -> Vec<u8> {
    let (w, h) = (FONT_SIZE.0 as usize, FONT_SIZE.1 as usize);
    let mut px = vec![0u8; w * h];
    for (n, glyph) in FONT.iter().enumerate() {
        for (x, column) in glyph.iter().enumerate() {
            for y in 0..7 {
                if column >> y & 1 == 1 {
                    px[y * w + n * 6 + x] = 255;
                }
            }
        }
    }
    px
}

/// What was pressed since the last frame, by keys, mouse or gamepad.
#[derive(Clone, Copy, Default)]
pub struct UiInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub accept: bool,
    /// Escape, or a gamepad's Start.
    pub back: bool,
    /// Where the mouse is, in picture px; `None` when it is not over the picture or has not moved.
    pub pointer: Option<[f32; 2]>,
    /// The mouse was moved this frame, so it and not the keys says what is chosen.
    pub moved: bool,
    pub click: bool,
    /// The mouse button is down.
    pub held: bool,
    /// Seconds since the last frame, for whatever moves in the UI.
    pub dt: f32,
}

/// How the world is seen, so that a UI can put something over a thing in it.
#[derive(Clone, Copy, Default)]
pub struct View {
    pub center: [f32; 2],
    pub angle: f32,
    pub squash: f32,
    /// Picture px a world px of height goes up.
    pub rise: f32,
}

/// A frame's UI. `size` is the picture's, in px.
#[derive(Default)]
pub struct Ui {
    pub quads: Vec<UiQuad>,
    pub size: [f32; 2],
    /// How much of their own opacity the things drawn from now on have, 0 to 1. 1 at the start of a frame.
    pub alpha: f32,
    pub view: View,
}

/// The width of a line of text, in px.
pub fn width(text: &str, scale: f32) -> f32 {
    (text.chars().count() as f32 * ADVANCE - 1.0).max(0.0) * scale
}

/// The width of a `Ui::key`.
pub fn key_width(name: &str) -> f32 {
    width(name, 1.0) + 6.0
}

impl Ui {
    /// Empties it for a new frame of a picture this big.
    pub fn clear(&mut self, size: [f32; 2]) {
        self.quads.clear();
        self.size = size;
        self.alpha = 1.0;
    }

    /// Where in the picture a place in the world is, `z` px above the ground.
    pub fn over(&self, at: [f32; 2], z: f32) -> [f32; 2] {
        let v = &self.view;
        let (s, c) = v.angle.sin_cos();
        let d = [at[0] - v.center[0], at[1] - v.center[1]];
        [(d[0] * c - d[1] * s + self.size[0] * 0.5).round(), ((d[0] * s + d[1] * c) * v.squash - z * v.rise + self.size[1] * 0.5).round()]
    }

    fn seen(&self, c: Colour) -> Colour {
        [c[0], c[1], c[2], (c[3] as f32 * self.alpha.clamp(0.0, 1.0)).round() as u8]
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, colour: Colour) {
        if w > 0.0 && h > 0.0 {
            self.quads.push(UiQuad { rect: [x.round(), y.round(), w.round(), h.round()], uv: [0.0; 4], colour: self.seen(colour) });
        }
    }

    /// The outline of a rectangle, 1 px thick, inside it.
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, colour: Colour) {
        self.rect(x, y, w, 1.0, colour);
        self.rect(x, y + h - 1.0, w, 1.0, colour);
        self.rect(x, y + 1.0, 1.0, h - 2.0, colour);
        self.rect(x + w - 1.0, y + 1.0, 1.0, h - 2.0, colour);
    }

    /// Darkens the whole picture: 0 not at all, 1 to black.
    pub fn dim(&mut self, by: f32) {
        self.rect(0.0, 0.0, self.size[0], self.size[1], [8, 8, 14, (by.clamp(0.0, 1.0) * 255.0) as u8]);
    }

    /// A dark box with a thin edge, to put text on.
    pub fn panel(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.rect(x, y, w, h, [12, 12, 18, 215]);
        self.frame(x, y, w, h, [96, 92, 84, 255]);
    }

    /// A bar that is `part` (0..1) full.
    pub fn bar(&mut self, x: f32, y: f32, w: f32, h: f32, part: f32, fill: Colour, back: Colour) {
        self.rect(x, y, w, h, INK);
        self.rect(x + 1.0, y + 1.0, w - 2.0, h - 2.0, back);
        self.rect(x + 1.0, y + 1.0, ((w - 2.0) * part.clamp(0.0, 1.0)).ceil(), h - 2.0, fill);
    }

    /// Text with its top left at x, y; `scale` whole picture px to a font px. A character the font does not have
    /// is drawn as `?`. Returns the width.
    pub fn text(&mut self, x: f32, y: f32, scale: f32, colour: Colour, text: &str) -> f32 {
        let (x, y, colour) = (x.round(), y.round(), self.seen(colour));
        for (n, c) in text.chars().enumerate() {
            let code = if (' '..='~').contains(&c) { c as u32 - 32 } else { '?' as u32 - 32 };
            if code != 0 {
                self.quads.push(UiQuad { rect: [x + n as f32 * ADVANCE * scale, y, 5.0 * scale, 7.0 * scale], uv: [code as f32 * 6.0, 0.0, 5.0, 7.0], colour });
            }
        }
        width(text, scale)
    }

    /// Text with a dark copy one font px down and right of it, so it reads on any ground.
    pub fn label(&mut self, x: f32, y: f32, scale: f32, colour: Colour, text: &str) -> f32 {
        self.text(x + scale, y + scale, scale, [INK[0], INK[1], INK[2], colour[3]], text);
        self.text(x, y, scale, colour, text)
    }

    /// A rectangle that goes from one opacity to another, along its width or down its height.
    pub fn fade(&mut self, [x, y, w, h]: [f32; 4], colour: Colour, from: f32, to: f32, down: bool) {
        let long = if down { h } else { w };
        let n = (long / 2.0).ceil().clamp(1.0, 24.0);
        for i in 0..n as usize {
            let (a, b) = ((i as f32 * long / n).round(), ((i + 1) as f32 * long / n).round());
            let c = [colour[0], colour[1], colour[2], (colour[3] as f32 * (from + (to - from) * (i as f32 + 0.5) / n)) as u8];
            if down { self.rect(x, y + a, w, b - a, c) } else { self.rect(x + a, y, b - a, h, c) }
        }
    }

    /// A picture in one colour, drawn in text: a px for every `#`.
    pub fn icon(&mut self, x: f32, y: f32, colour: Colour, rows: &[&str]) {
        for (n, row) in rows.iter().enumerate() {
            let mut at = 0;
            for run in row.as_bytes().chunk_by(|a, b| a == b) {
                if run[0] == b'#' {
                    self.rect(x + at as f32, y + n as f32, run.len() as f32, 1.0, colour);
                }
                at += run.len();
            }
        }
    }

    /// A key of the keyboard with its name on it, 11 px tall. Returns the width.
    pub fn key(&mut self, x: f32, y: f32, name: &str) -> f32 {
        let w = key_width(name);
        self.rect(x + 1.0, y, w - 2.0, 11.0, [40, 38, 44, 255]);
        self.rect(x, y + 1.0, w, 9.0, [40, 38, 44, 255]);
        self.rect(x + 1.0, y + 1.0, w - 2.0, 8.0, [226, 220, 204, 255]);
        self.rect(x + 1.0, y + 9.0, w - 2.0, 1.0, [150, 142, 128, 255]);
        self.text(x + 3.0, y + 2.0, 1.0, [36, 34, 42, 255], name);
        w
    }

    /// A label in the middle of the picture's width.
    pub fn centred(&mut self, y: f32, scale: f32, colour: Colour, text: &str) {
        self.label(((self.size[0] - width(text, scale)) * 0.5).floor(), y, scale, colour, text);
    }
}

/// One line of a menu.
pub enum Item {
    Button(String),
    /// A name and how far along it is, 0 to 1.
    Slider(String, f32),
    Switch(String, bool),
}

/// What a frame's input did in a menu.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Did {
    /// Another line is chosen.
    Moved,
    /// The button on this line was taken.
    Took(usize),
    /// The slider or the switch on this line has a new value.
    Set(usize),
}

/// A list in the middle of the picture under a heading. Up and down (or the mouse) move the choice; accept (or a
/// click) takes a button or flips a switch; left and right (or dragging) move a slider.
pub struct Menu {
    pub heading: String,
    pub items: Vec<Item>,
    pub chosen: usize,
    /// Seconds it has been there: it comes up out of nothing.
    age: f32,
    /// Where the light behind the chosen line is, in lines: it glides after the choice.
    glow: f32,
    /// The slider the mouse has hold of.
    grabbed: Option<usize>,
}

const ROW: f32 = 15.0;
/// A slider is 20 marks of 3 px, each 1 px from the next.
const MARKS: f32 = 20.0;
const TRACK: f32 = MARKS * 4.0;

impl Menu {
    pub fn new(heading: &str, items: Vec<Item>) -> Menu {
        Menu { heading: heading.to_string(), items, chosen: 0, age: 0.0, glow: 0.0, grabbed: None }
    }

    /// Lines of buttons only.
    pub fn list(heading: &str, items: &[&str]) -> Menu {
        Menu::new(heading, items.iter().map(|s| Item::Button(s.to_string())).collect())
    }

    /// Chooses a line without the light gliding there.
    pub fn choose(&mut self, n: usize) {
        self.chosen = n;
        self.glow = n as f32;
    }

    /// The name on a line.
    pub fn name(&self, n: usize) -> &str {
        match &self.items[n] {
            Item::Button(s) | Item::Slider(s, _) | Item::Switch(s, _) => s,
        }
    }

    /// The heading's scale: as large as the picture has room for.
    fn scale(&self, size: [f32; 2]) -> f32 {
        if width(&self.heading, 3.0) < size[0] - 24.0 && size[1] >= 200.0 { 3.0 } else { 2.0 }
    }

    /// Px from the top of the heading to the first line.
    fn head(&self, size: [f32; 2]) -> f32 {
        self.scale(size) * 7.0 + 22.0
    }

    /// Where each line is: x, y, width, height.
    fn rows(&self, size: [f32; 2]) -> Vec<[f32; 4]> {
        let wide = self.items.iter().any(|i| !matches!(i, Item::Button(_)));
        let w = if wide { 226.0f32.min(size[0] - 8.0) } else { (0..self.items.len()).map(|n| width(self.name(n), 1.0)).fold(70.0, f32::max) + 50.0 };
        let tall = self.head(size) + self.items.len() as f32 * ROW;
        let top = ((size[1] - tall) * 0.5 - 4.0).max(4.0).floor() + self.head(size);
        (0..self.items.len()).map(|n| [((size[0] - w) * 0.5).floor(), top + n as f32 * ROW, w, ROW]).collect()
    }

    /// Where the slider of a line begins.
    fn track(row: &[f32; 4]) -> f32 {
        row[0] + row[2] - TRACK - 36.0
    }

    /// Takes a frame's input.
    pub fn step(&mut self, input: &UiInput, size: [f32; 2]) -> Option<Did> {
        self.age += input.dt;
        self.glow += (self.chosen as f32 - self.glow) * (1.0 - (-input.dt * 22.0).exp());
        let n = self.items.len();
        if n == 0 {
            return None;
        }
        let (rows, was) = (self.rows(size), self.chosen);
        if input.up {
            self.chosen = (self.chosen + n - 1) % n;
        }
        if input.down {
            self.chosen = (self.chosen + 1) % n;
        }
        if !input.held && !input.click {
            self.grabbed = None;
        }
        let under = input.pointer.and_then(|p| rows.iter().position(|r| p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]));
        if let (Some(i), true, None) = (under, input.moved || input.click, self.grabbed) {
            self.chosen = i;
        }
        let clicked = input.click && under.is_some();
        let i = self.chosen;
        let aside = input.right as i32 as f32 - input.left as i32 as f32;
        match &mut self.items[i] {
            Item::Button(_) if input.accept || clicked => return Some(Did::Took(i)),
            Item::Switch(_, on) if input.accept || clicked || aside != 0.0 => {
                *on = !*on;
                return Some(Did::Set(i));
            }
            Item::Slider(_, v) => {
                let from = Menu::track(&rows[i]);
                if clicked && input.pointer.is_some_and(|p| p[0] >= from - 6.0) {
                    self.grabbed = Some(i);
                }
                let mut new = *v + aside * 0.05;
                if let (Some(_), Some(p)) = (self.grabbed, input.pointer) {
                    new = (p[0] - from) / TRACK;
                }
                let new = ((new * MARKS).round() / MARKS).clamp(0.0, 1.0);
                if new != *v {
                    *v = new;
                    return Some(Did::Set(i));
                }
            }
            _ => {}
        }
        (self.chosen != was).then_some(Did::Moved)
    }

    pub fn draw(&self, ui: &mut Ui) {
        let rows = self.rows(ui.size);
        let Some(first) = rows.first() else { return };
        let before = ui.alpha;
        ui.alpha *= (self.age / 0.16).min(1.0);
        // it settles into place from a little below
        let drop = ((1.0 - self.age / 0.16).max(0.0).powi(2) * 6.0).round();
        heading(ui, first[1] - self.head(ui.size) + drop, self.scale(ui.size), &self.heading);

        // the light behind the chosen line, brightest in the middle
        let (y, half) = (first[1] + (self.glow * ROW).round() + drop, (first[2] * 0.5).floor());
        for (from, to, x) in [(0.0, 1.0, first[0]), (1.0, 0.0, first[0] + half)] {
            ui.fade([x, y, half, ROW - 1.0], [236, 190, 96, 70], from, to, false);
            ui.fade([x, y, half, 1.0], [236, 190, 96, 170], from, to, false);
            ui.fade([x, y + ROW - 2.0, half, 1.0], [236, 190, 96, 170], from, to, false);
        }
        for (n, (r, item)) in rows.iter().zip(&self.items).enumerate() {
            let colour = if n == self.chosen { [255, 226, 150, 255] } else { [206, 202, 190, 255] };
            let (left, y) = (r[0] + 10.0, r[1] + 3.0 + drop);
            match item {
                Item::Button(name) => ui.centred(y, 1.0, colour, name),
                Item::Slider(name, v) => {
                    ui.label(left, y, 1.0, colour, name);
                    let from = Menu::track(r);
                    ui.rect(from - 2.0, y - 1.0, TRACK + 3.0, 9.0, [12, 12, 18, 200]);
                    for m in 0..MARKS as usize {
                        let on = (m as f32) < (v * MARKS).round();
                        ui.rect(from + m as f32 * 4.0, y + 1.0, 3.0, 5.0, if !on { [58, 56, 62, 255] } else if n == self.chosen { GOLD } else { [176, 150, 98, 255] });
                    }
                    let part = format!("{:.0}", v * 100.0);
                    ui.label(r[0] + r[2] - 10.0 - width(&part, 1.0), y, 1.0, colour, &part);
                }
                Item::Switch(name, on) => {
                    ui.label(left, y, 1.0, colour, name);
                    let x = r[0] + r[2] - 32.0;
                    ui.rect(x, y - 1.0, 22.0, 9.0, if *on { [112, 88, 44, 255] } else { [40, 38, 44, 255] });
                    ui.rect(if *on { x + 12.0 } else { x + 1.0 }, y, 9.0, 7.0, if *on { GOLD } else { [120, 116, 110, 255] });
                    let word = if *on { "On" } else { "Off" };
                    ui.label(x - 6.0 - width(word, 1.0), y, 1.0, colour, word);
                }
            }
        }
        ui.alpha = before;
    }
}

/// A heading in the middle of the picture's width, over a thin line with a diamond in it.
pub fn heading(ui: &mut Ui, y: f32, scale: f32, text: &str) {
    ui.centred(y, scale, WHITE, text);
    let (mid, line) = ((ui.size[0] * 0.5).floor(), y + scale * 7.0 + 7.0);
    ui.fade([mid - 80.0, line, 74.0, 1.0], GOLD, 0.0, 1.0, false);
    ui.fade([mid + 7.0, line, 74.0, 1.0], GOLD, 1.0, 0.0, false);
    ui.icon(mid - 2.0, line - 2.0, GOLD, &["..#..", ".###.", "#####", ".###.", "..#.."]);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f32; 2] = [400.0, 300.0];

    fn menu() -> Menu {
        Menu::new("OPTIONS", vec![Item::Slider("Music".into(), 0.5), Item::Switch("Shake".into(), true), Item::Button("Back".into())])
    }

    #[test]
    fn keys_choose_change_and_take() {
        let mut m = menu();
        let press = |f: fn(&mut UiInput)| {
            let mut i = UiInput::default();
            f(&mut i);
            i
        };
        assert_eq!(m.step(&press(|i| i.right = true), SIZE), Some(Did::Set(0)));
        assert!(matches!(m.items[0], Item::Slider(_, v) if (v - 0.55).abs() < 1e-6));
        assert_eq!(m.step(&press(|i| i.accept = true), SIZE), None);
        assert_eq!(m.step(&press(|i| i.down = true), SIZE), Some(Did::Moved));
        assert_eq!(m.step(&press(|i| i.accept = true), SIZE), Some(Did::Set(1)));
        assert!(matches!(m.items[1], Item::Switch(_, false)));
        m.step(&press(|i| i.down = true), SIZE);
        assert_eq!(m.step(&press(|i| i.accept = true), SIZE), Some(Did::Took(2)));
    }

    #[test]
    fn the_mouse_drags_a_slider_and_lets_go() {
        let mut m = menu();
        let rows = m.rows(SIZE);
        let (x, y) = (Menu::track(&rows[0]), rows[0][1] + 5.0);
        let at = |x: f32, y: f32, click: bool, held: bool| UiInput { pointer: Some([x, y]), moved: true, click, held, ..UiInput::default() };
        assert_eq!(m.step(&at(x, y, true, true), SIZE), Some(Did::Set(0)));
        // held, it follows the mouse even off its line and past its end
        assert_eq!(m.step(&at(x + 500.0, rows[2][1] + 5.0, false, true), SIZE), Some(Did::Set(0)));
        assert!(matches!(m.items[0], Item::Slider(_, v) if v == 1.0));
        assert_eq!(m.step(&at(x, rows[1][1] + 5.0, false, false), SIZE), Some(Did::Moved));
        assert!(matches!(m.items[0], Item::Slider(_, v) if v == 1.0));
    }
}
