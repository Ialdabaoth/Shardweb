//! Grows nOvum's tree species with the self-organizing model in examples/novum/grow.rs, times it, and writes
//! pictures to out/grow/: each species grown alone, one species season by season, and a grove where neighbours
//! shade each other. Opens no window.
//!
//!   cargo run --release --example treegrow

#[path = "../novum/grow.rs"]
mod grow;

use grow::{draw, preview, species, Grove};
use std::time::Instant;

const BG: [u8; 3] = [26, 31, 39];

fn save(name: &str, grove: &Grove) {
    let (rgba, w, h) = preview(&draw(grove), 3, BG);
    let path = std::path::PathBuf::from(format!("out/grow/{name}.png"));
    susuki::render::write_png(&path, &rgba, w as u32, h as u32).expect("write png");
}

fn main() {
    let all = species();
    println!("species grown alone in a 64 x 64 x 56 px space, 2 px shadow cells:");
    for (n, sp) in all.iter().enumerate() {
        let mut g = Grove::new([64, 64, 56], 2.0);
        g.plant(*sp, [32.0, 32.0], 11 + n as u64);
        let t0 = Instant::now();
        for _ in 0..sp.seasons {
            g.season();
        }
        let grew = t0.elapsed();
        let t1 = Instant::now();
        let sheet = draw(&g);
        let drew = t1.elapsed();
        let t = &g.trees[0];
        let alive = t.nodes.iter().filter(|n| n.alive).count();
        let tips = t.nodes.iter().filter(|n| n.alive && n.main.is_none()).count();
        println!(
            "  {:15} {} seasons: {:5} internodes alive ({} shed), {:4} tips; grow {:6.2} ms, into slices {:5.2} ms",
            sp.name, sp.seasons, alive, t.nodes.len() - alive, tips, grew.as_secs_f64() * 1e3, drew.as_secs_f64() * 1e3
        );
        let _ = sheet;
        save(&format!("species-{n}"), &g);
    }

    // one tree, season by season
    let mut g = Grove::new([64, 64, 56], 2.0);
    g.plant(all[0], [32.0, 32.0], 11);
    for s in 1..=all[0].seasons {
        g.season();
        if [3, 6, 9, 14].contains(&s) {
            save(&format!("season-{s:02}"), &g);
        }
    }

    // a grove: one tree alone on the left, three close together on the right; same species, same seasons
    let mut g = Grove::new([176, 72, 56], 2.0);
    g.plant(all[0], [36.0, 36.0], 21);
    for (k, x) in [104.0, 126.0, 148.0].iter().enumerate() {
        g.plant(all[0], [*x, 36.0 + (k as f32 - 1.0) * 4.0], 31 + k as u64);
    }
    let t0 = Instant::now();
    for _ in 0..all[0].seasons {
        g.season();
    }
    println!("grove of 4 trees, {} seasons: {:.2} ms", all[0].seasons, t0.elapsed().as_secs_f64() * 1e3);
    for (k, t) in g.trees.iter().enumerate() {
        let alive: Vec<_> = t.nodes.iter().filter(|n| n.alive).collect();
        let (minx, maxx) = alive.iter().fold((f32::MAX, f32::MIN), |(a, b), n| (a.min(n.pos[0]), b.max(n.pos[0])));
        let top = alive.iter().fold(0.0f32, |a, n| a.max(n.pos[2]));
        println!("  tree {k}: {} internodes alive, crown {:.0} px wide, {:.0} px tall", alive.len(), maxx - minx, top);
    }
    save("grove", &g);

    // a big forest, for timing only: 200 trees in a 1000 x 1000 px stand
    let mut g = Grove::new([1000, 1000, 64], 2.0);
    let mut r = grow::Rng::new(5);
    for k in 0..200 {
        let sp = all[[0, 0, 1, 2, 3, 5][k % 6]];
        g.plant(sp, [40.0 + r.f() * 920.0, 40.0 + r.f() * 920.0], 100 + k as u64);
    }
    let t0 = Instant::now();
    for _ in 0..14 {
        g.season();
    }
    let grew = t0.elapsed();
    let t1 = Instant::now();
    let nodes: usize = g.trees.iter().map(|t| t.nodes.len()).sum();
    let _ = draw(&g);
    println!("forest of 200 trees, 14 seasons, one core: grow {:.0} ms, into slices {:.0} ms ({} internodes)", grew.as_secs_f64() * 1e3, t1.elapsed().as_secs_f64() * 1e3, nodes);
}
