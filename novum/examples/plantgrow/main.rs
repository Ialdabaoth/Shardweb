//! Grows nOvum's small plants (grass, fern, flowers, vegetables, moss) with the rules in examples/novum/plants.rs,
//! times them, and writes out/grow/plants-<kind>.png: each plant at four ages, left to right. Opens no window.
//!
//!   cargo run --release --example plantgrow

#[allow(dead_code)]
#[path = "../novum/grow.rs"]
mod grow;
#[path = "../novum/plants.rs"]
mod plants;

use plants::{plant, Kind};
use std::time::Instant;

const BG: [u8; 3] = [26, 31, 39];
const AGES: [f32; 4] = [0.15, 0.4, 0.7, 1.0];

fn main() {
    std::fs::create_dir_all("out/grow").ok();
    for kind in Kind::ALL {
        let mut frames = Vec::new();
        let t0 = Instant::now();
        for (i, age) in AGES.iter().enumerate() {
            frames.push(plant(kind, *age, 7 + i as u64));
        }
        let took = t0.elapsed().as_secs_f64() * 1e3 / AGES.len() as f64;
        let pics: Vec<_> = frames.iter().map(|s| grow::preview(s, 4, BG)).collect();
        let w: usize = pics.iter().map(|p| p.1).sum();
        let h = pics.iter().map(|p| p.2).max().unwrap();
        let mut out = vec![0u8; w * h * 4];
        for px in out.chunks_mut(4) {
            px.copy_from_slice(&[BG[0], BG[1], BG[2], 255]);
        }
        let mut x0 = 0;
        for (rgba, pw, ph) in &pics {
            for y in 0..*ph {
                let dy = h - ph + y;
                let src = &rgba[y * pw * 4..(y + 1) * pw * 4];
                out[(dy * w + x0) * 4..(dy * w + x0 + pw) * 4].copy_from_slice(src);
            }
            x0 += pw;
        }
        let name = format!("{kind:?}").to_lowercase();
        let path = std::path::PathBuf::from(format!("out/grow/plants-{name}.png"));
        susuki::render::write_png(&path, &out, w as u32, h as u32).expect("write png");
        println!("  {name:10} {:5.2} ms per plant (grow + slices)", took);
    }
}
