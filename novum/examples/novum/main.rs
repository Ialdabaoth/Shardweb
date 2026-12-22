//! nOvum, a first slice on the Susuki engine: a town square with a guild dojo, a portal, a shard to reclaim and a
//! boss to redeem. Started from the field (examples/field); its fight is unchanged in `game.rs`.
//!
//!   cargo run --release --example novum                               play it (opens a window)
//!   cargo run --release --example novum -- --bench                    a stand-in player walks it, PASS/FAIL lines
//!   cargo run --release --example novum -- --bench --scene fight-test the field's scripted fight, unchanged
//!
//! `field.rs` plants the meadow (the shrine yard is the square), `quest.rs` is the walkthrough, `game.rs` the fight.

mod arena;
#[allow(dead_code)]
mod cave;
#[allow(dead_code)]
mod land;
#[allow(dead_code)]
mod ecology;
mod insects;
#[allow(dead_code)]
mod people;
#[allow(dead_code)]
mod grow;
mod field;
mod game;
mod hud;
mod quest;
mod settings;
mod sounds;

use game::{Game, Input, Script, State, What};
use quest::{Guide, Quest, Step};
use hud::{Hud, Screen, Standing};
use settings::Settings;
use susuki::app::{self, Args, Ask, Keys, Play, Setup};
use susuki::ui::{Ui, UiInput};
use susuki::assets::Assets;
use susuki::scene::Scene;
use susuki::sound::Sound;

/// The level the field plays unless told otherwise.

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
const HELP: &str = "\
novum [options]

  (no mode)         open a window: WASD or arrows run, the left mouse button (or J) strikes, the right one (or F)
                    guards, Q whirls, E looses a gale, R or Space dashes, Esc pauses
  --scene NAME      square (default): the walkthrough. With --bench a stand-in player plays it and prints PASS or
                    FAIL lines; the exit code is 1 if any check fails.
                    fight-test: the field's scripted fight, with PASS/FAIL checks
";

/// Who plays when nobody is at the keys: the fight test's script, which checks what happens, or the field's
/// stand-in player, which only plays.
enum Pilot {
    Test(Script),
    Guide(Guide),
}

/// The game as the engine's window and benchmark run it.
struct Fight {
    game: Game,
    pilot: Pilot,
    /// The walkthrough; the fight test has none.
    quest: Option<Quest>,
    hud: Hud,
    sounds: sounds::Sounds,
    /// Bandits when the fight began, and seconds since the last of them fell.
    foes_at_start: usize,
    quiet: f32,
    /// `Game::ticks` up to which the HUD has seen what happened.
    seen: u64,
}

impl Fight {
    fn new(game: Game, pilot: Pilot, quest: Option<Quest>, screen: Screen, settings: Settings) -> Fight {
        let foes_at_start = game.actors.iter().filter(|a| a.team != 0).count();
        Fight { game, pilot, quest, hud: Hud::new(screen, settings), sounds: sounds::Sounds::new(), foes_at_start, quiet: 0.0, seen: 0 }
    }

    fn foes(&self) -> usize {
        self.game.actors.iter().filter(|a| a.alive() && a.team != 0).count()
    }

    /// The walkthrough is over, and for how long.
    fn won_for(&self) -> Option<f32> {
        match &self.quest {
            Some(q) => (q.step == Step::Home).then_some(q.step_time),
            None => (self.foes_at_start > 0 && self.foes() == 0).then_some(self.quiet),
        }
    }
}

/// The screen the field opens on: the one `--ui` names; otherwise the title the first time a person plays, and
/// straight into the fight after that and whenever a script plays.
fn first_screen(args: &Args) -> Screen {
    static PLAYED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let again = PLAYED.swap(true, std::sync::atomic::Ordering::Relaxed);
    match args.ui.as_deref() {
        Some("title") => Screen::Title,
        Some("pause") => Screen::Paused,
        Some("options") => Screen::Options,
        Some("controls") => Screen::Controls,
        Some("won") => Screen::Won,
        Some("lost") => Screen::Lost,
        _ if again || args.bench || args.script => Screen::Playing,
        _ => Screen::Title,
    }
}

/// A person's own settings; a script or a benchmark always has the same ones, and writes none.
fn settings(args: &Args) -> Settings {
    if args.bench || args.script || args.hidden { Settings::default() } else { Settings::load() }
}

impl Play for Fight {
    fn update(&mut self, scene: &mut Scene, _assets: &Assets, keys: &Keys, cam_angle: f32, dt: f32) {
        // on the title the field is alive but nobody moves; once the fight is over the keys do nothing
        if self.hud.base() == Screen::Title {
            return;
        }
        let input = if self.hud.screen == Screen::Playing { Input { mv: keys.mv, slash: keys.primary, dash: keys.secondary, skills: keys.skills } } else { Input::default() };
        self.game.update(scene, &input, cam_angle, dt);
        if let Some(q) = &mut self.quest {
            q.after(&mut self.game, scene, dt);
        }
        if !self.hud.settings.shake {
            (scene.shake.amount, scene.shake.offset) = (0.0, [0.0, 0.0]);
        }
        self.quiet = if self.foes() == 0 { self.quiet + dt } else { 0.0 };
    }

    fn ui(&mut self, ui: &mut Ui, input: &UiInput) -> Ask {
        let player = self.game.actors.get(self.game.player);
        let over_for = match player {
            Some(p) if !p.alive() => Some((false, p.state_time)),
            _ => self.won_for().map(|t| (true, t)),
        };
        let me = self.game.player;
        let (near, crowd) = self.game.company();
        // in the walkthrough the marks top right are the shard's foes, and only while there
        let (foes, foes_at_start) = match &self.quest {
            Some(q) if q.in_shard() => q.foes(&self.game),
            Some(_) => (0, 0),
            None => (self.foes(), self.foes_at_start),
        };
        let mut now = Standing {
            health: player.map_or(0.0, |p| (p.health / p.kind.health).clamp(0.0, 1.0)),
            foes,
            foes_at_start,
            goal: self.quest.as_ref().map_or("", |q| q.goal()),
            said: self.quest.as_ref().and_then(|q| q.said),
            flash: self.quest.as_ref().map_or(9.0, |q| q.flash),
            spirit: self.game.spirit,
            ready: self.game.ready(),
            running: player.is_some_and(|p| p.state == State::Run),
            threat: self.game.threat().map(|a| a.pos),
            near,
            crowd,
            hurt: self.game.actors.iter().filter(|a| a.team != 0 && a.alive() && a.health < a.kind.health).map(|a| (a.pos, a.health / a.kind.health)).collect(),
            over_for,
            ..Standing::default()
        };
        // a whirl's cuts are told as swings and hits too, but they are not the strike
        let striking = player.is_some_and(|p| p.state == State::Slash);
        for e in self.game.events.iter().filter(|e| e.tick > self.seen) {
            match e.what {
                What::Swing { by } if by == me && striking => now.used[0] = true,
                What::Dash { by } if by == me => now.used[1] = true,
                What::Guard { by } if by == me => now.used[2] = true,
                What::Whirl { by } if by == me => now.used[3] = true,
                What::Gale { by } if by == me => now.used[4] = true,
                What::Parry { by, .. } if by == me => now.turned = true,
                What::Hit { by, .. } if by == me && striking => now.landed = true,
                What::Refused { by } if by == me => now.refused = true,
                _ => {}
            }
        }
        self.seen = self.game.ticks;
        self.hud.draw(ui, input, &now)
    }

    fn has_sound(&self) -> bool {
        true
    }

    fn sound(&mut self, scene: &Scene, sound: &mut Sound, cam_angle: f32) {
        self.sounds.frame(&self.game, scene, sound, cam_angle, &mut self.hud);
    }

    fn fixed_camera(&self) -> bool {
        true
    }

    fn has_menu(&self) -> bool {
        true
    }

    fn paused(&self) -> bool {
        self.hud.base() == Screen::Paused
    }

    fn auto(&mut self, scene: &mut Scene, assets: &Assets, cam_angle: f32, dt: f32) {
        match &mut self.pilot {
            Pilot::Test(script) => script.frame(&mut self.game, scene, assets, cam_angle, dt),
            Pilot::Guide(guide) => {
                let q = self.quest.as_mut().expect("the guide walks the quest");
                guide.frame(&mut self.game, q, scene, cam_angle, dt);
                q.after(&mut self.game, scene, dt);
            }
        }
    }

    fn done(&self) -> bool {
        match &self.pilot {
            Pilot::Test(script) => script.done(),
            Pilot::Guide(guide) => guide.done(),
        }
    }

    fn report(&self, cut: bool) -> bool {
        match &self.pilot {
            Pilot::Test(script) => script.report(cut),
            Pilot::Guide(_) => quest::report(self.quest.as_ref().expect("the guide walks the quest"), &self.game, cut),
        }
    }

    fn focus(&self) -> [f32; 2] {
        self.game.focus()
    }

    /// The window's title says how the fight stands too.
    fn status(&self) -> String {
        let health = self.game.actors.get(self.game.player).map_or(0.0, |p| p.health);
        let foes = self.game.actors.iter().filter(|a| a.alive() && a.team != 0).count();
        let goal = self.quest.as_ref().map_or("", |q| q.goal());
        format!("nOvum: health {health:.0}, {foes} foes left. {goal}")
    }

    fn stats(&self) -> String {
        let g = &self.game;
        format!("{} actors, {} solid shapes, {} ticks stepped and {} skipped by hit-stop", g.actors.len(), g.world.colliders.len(), g.ticks, g.frozen)
    }
}

fn make(args: &Args, assets: &Assets) -> Result<Setup, String> {
    match args.scene.as_deref().unwrap_or("square") {
        "square" => {
            // the field's meadow, planted by rule; the walkthrough brings its own cast
            let (mut scene, mut stage) = field::build(assets, 7)?;
            stage.bandits.clear();
            let (mut game, _) = Game::field(assets, &mut scene, stage)?;
            let quest = Quest::new(&mut game, assets, &mut scene)?;
            scene.focus = game.actors[game.player].pos;
            let play: Box<dyn Play> = Box::new(Fight::new(game, Pilot::Guide(Guide::new()), Some(quest), first_screen(args), settings(args)));
            Ok(Setup { play: Some(play), keep_in: true, scale: 3.0, tilt: 30.0, ..Setup::new(scene) })
        }
        "fight-test" => {
            let (mut scene, arena) = arena::build(assets, 7)?;
            let (game, dummy) = Game::fight_test(assets, &mut scene, &arena)?;
            let play: Box<dyn Play> = Box::new(Fight::new(game, Pilot::Test(Script::new(&arena, dummy)), None, Screen::Playing, settings(args)));
            Ok(Setup { play: Some(play), ..Setup::new(scene) })
        }
        "lightlab" => lightlab(assets),
        "people" => people_lineup(assets),
        "peoplewalk" => people_walk(assets),
        "bearings" => bearings(assets),
        "sizes" => size_ladder(assets),
        "swing" => swing_show(assets),
        "cast" => cast_show(assets),
        "monk" => monk_show(assets),
        "spell" => spell_show(assets),
        "red" => red_show(assets),
        "duet" => duet_show(assets),
        "cave" => cave_walk(assets, args),
        "bigcave" => big_cave_walk(assets, args),
        "bugs" => bug_meadow(assets, args),
        "meadow" => meadow(assets, args),
        "shard" => shard_view(assets, args),
        "timelapse" => timelapse(assets, args),
        other => Err(format!("unknown scene {other}: there are square, fight-test and lightlab")),
    }
}

/// The grown trees and plants (examples/growexport) in rows, each lit by its normals and beside it in the next row
/// its flat twin lit the old way, round a campfire: try `--day 0.9` (night), `--day 0.35` and `--day 0.65`.
fn lightlab(assets: &Assets) -> Result<Setup, String> {
    use susuki::scene::{Light, Motion, Object};
    // each species twice side by side: lit by its normals (left), flat twin lit the old way (right)
    let trees = ["forest-tree", "willow", "umbrella-pine"];
    let plants = ["sunflower", "corn", "tomato", "pumpkin", "fern", "lupine"];
    let mut objects = Vec::new();
    let mut put = |id: String, pos: [f32; 2]| -> Result<(), String> {
        let def = assets.def(&id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        objects.push(Object { tall: 1.0, def, paint: 0, pos, turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
        Ok(())
    };
    for (i, t) in trees.iter().enumerate() {
        put(format!("grown-{t}"), [36.0 + i as f32 * 120.0, 96.0])?;
    }
    for (i, p) in plants.iter().enumerate() {
        put(format!("grown-{p}"), [20.0 + i as f32 * 60.0, 200.0])?;
        put(format!("grown-{p}-flat"), [44.0 + i as f32 * 60.0, 200.0])?;
    }
    let world = [360.0, 270.0];
    let mut scene = Scene::new(objects, world, None, susuki::effects::Effects::new(&assets.sprites));
    scene.lights.push(Light { pos: [180.0, 140.0], radius: 160.0, colour: [1.0, 0.7, 0.4], strength: 1.0 });
    scene.day = Some(susuki::app::var("DAY").ok().and_then(|v| v.parse().ok()).unwrap_or(0.65));
    // DAY_SECS: let the sun move (for filming the shadows round)
    scene.day_secs = susuki::app::var("DAY_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    scene.focus = [180.0, 140.0];
    Ok(Setup { scale: 3.0, tilt: 40.0, ..Setup::new(scene) })
}

/// People (people.rs) beside the swordsman for scale: the Smith from the front, three quarters, the side and the
/// back, on grass, in daylight and a lamp. DAY sets the hour.
fn people_lineup(assets: &Assets) -> Result<Setup, String> {
    use susuki::scene::{Light, Motion, Object};
    let mut objects = Vec::new();
    let mut put = |id: &str, pos: [f32; 2], turn: f32| -> Result<(), String> {
        let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        objects.push(Object { tall: 1.0, def, paint: 0, pos, turn, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
        Ok(())
    };
    // PEOPLE_2X: the twice-as-fine Smith, everything placed twice as far apart (the 1x swordsman drawn twice as
    // big, for size only)
    let k2 = if susuki::app::var("PEOPLE_2X").is_ok() { 2.0 } else { 1.0 };
    let id = susuki::app::var("PEOPLE_ID").unwrap_or_else(|_| "person-smith".into());
    let smith = if k2 > 1.0 { "person-smith-2x" } else { id.as_str() };
    put("swordsman-idle", [40.0 * k2, 60.0 * k2], 0.0)?;
    let ids: Vec<String> = susuki::app::var("PEOPLE_IDS").map(|v| v.split(',').map(String::from).collect()).unwrap_or_default();
    for (k, turn) in [0.0f32, 0.785, 1.571, 3.142].iter().enumerate() {
        let (one, turn) = if ids.len() == 4 { (ids[k].as_str(), 0.0) } else { (smith, *turn) };
        put(one, [(80.0 + k as f32 * 40.0) * k2, 60.0 * k2], turn)?;
    }
    if k2 == 1.0 {
        for (k, id) in ["grown-tuft", "grown-daisy", "grown-tuft", "grown-fern"].iter().enumerate() {
            let _ = put(id, [30.0 + k as f32 * 52.0, 82.0], k as f32);
        }
    }
    objects[0].scale = k2;
    let mut scene = Scene::new(objects, [260.0 * k2, 120.0 * k2], None, susuki::effects::Effects::new(&assets.sprites));
    scene.day = Some(susuki::app::var("DAY").ok().and_then(|v| v.parse().ok()).unwrap_or(0.4));
    scene.lights.push(Light { pos: [200.0 * k2, 70.0 * k2], radius: 50.0 * k2, colour: [1.0, 0.7, 0.4], strength: 1.0 });
    scene.focus = [125.0 * k2, 55.0 * k2];
    Ok(Setup { scale: 4.0, tilt: 40.0, ..Setup::new(scene) })
}

/// The Smith walking a ring round the swordsman and herself idling, filmed: her facing snaps to eight ways
/// (WALK_FREE: turns freely), as classic sprites do, which keeps each frame crisp.
fn people_walk(assets: &Assets) -> Result<Setup, String> {
    use susuki::scene::{Light, Motion, Object};
    let mut objects = Vec::new();
    let mut put = |id: &str, pos: [f32; 2], turn: f32| -> Result<usize, String> {
        let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        objects.push(Object { tall: 1.0, def, paint: 0, pos, turn, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
        Ok(objects.len() - 1)
    };
    let centre = [90.0, 64.0];
    put("swordsman-idle", centre, 0.0)?;
    put("person-smith-idle", [centre[0] + 60.0, centre[1] - 4.0], 0.0)?;
    let walker = put("person-smith-walk", [centre[0], centre[1] + 30.0], 0.0)?;
    // her tail: a chain of locks hung from its root, swinging as she moves (people.rs `lock`)
    let mut locks = Vec::new();
    for k in 0..people::LOCKS.len() {
        locks.push(put(&format!("person-lock-{k}"), [centre[0], centre[1] + 30.0], 0.0)?);
    }
    for (k, id) in ["grown-tuft", "grown-daisy", "grown-tuft", "grown-fern", "grown-tuft"].iter().enumerate() {
        let _ = put(id, [30.0 + k as f32 * 37.0, 108.0 - (k % 2) as f32 * 80.0], k as f32);
    }
    let mut scene = Scene::new(objects, [200.0, 130.0], None, susuki::effects::Effects::new(&assets.sprites));
    scene.day = Some(susuki::app::var("DAY").ok().and_then(|v| v.parse().ok()).unwrap_or(0.5));
    scene.lights.push(Light { pos: [170.0, 70.0], radius: 50.0, colour: [1.0, 0.7, 0.4], strength: 1.0 });
    scene.focus = [110.0, 62.0];
    let spacing = app::tilted(40.0).1;
    let chain = Chain::new(locks, people::LOCK_GAP);
    Ok(Setup { play: Some(Box::new(RingWalk { walker, centre, t: 0.0, chain, spacing })), scale: 4.0, tilt: 40.0, ..Setup::new(scene) })
}

/// The cast: a candidate for every guild in two rows, all turning together a step at a time (CAST_TURN=0: still).
fn cast_show(assets: &Assets) -> Result<Setup, String> {
    use susuki::scene::{Light, Motion, Object};
    let mut objects = Vec::new();
    let names = ["fighter", "thief", "white-mage", "black-mage", "green-mage", "smith2", "monk", "sage", "red-mage", "bard"];
    for (k, name) in names.iter().enumerate() {
        // the Monk stands in the same idle her kata uses, braids and sashes hung as chains below
        let id = if *name == "monk" { "person-monk-idle".to_string() } else { format!("person-cast-{name}") };
        let def = assets.def(&id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        let pos = [28.0 + (k % 5) as f32 * 45.0, 84.0 + (k / 5) as f32 * 112.0];
        objects.push(Object { tall: 1.0, def, paint: 0, pos, turn: 0.0, alt: 0.0, phase: k as f32 * 0.13, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
    }
    // the Green Mage's eagle on the wing beside her; the Black Mage's wand throws its light, sparks rising from it
    let eagle = assets.def("person-pet-eagle").ok_or("no eagle: run growexport")?;
    let (gm, bm) = (objects[4].pos, objects[3].pos);
    objects.push(Object { tall: 1.0, def: eagle, paint: 0, pos: [gm[0] + 13.0, gm[1] - 2.0], turn: 0.0, alt: 36.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
    let spark = assets.def("bug-firefly").ok_or("no firefly sprite")?;
    for k in 0..5 {
        objects.push(Object { tall: 1.0, def: spark, paint: 0, pos: [bm[0] + 8.0, bm[1] + 3.0], turn: 0.0, alt: 14.0, phase: k as f32 * 0.37, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
    }
    let monk_at = objects[6].pos;
    let mut strands = Vec::new();
    for st in 0..4 {
        let braid = st < 2;
        let sizes: &[f32] = if braid { &people::BRAID } else { &people::SASH };
        let mut links = Vec::new();
        for k in 0..sizes.len() {
            let def = assets.def(&format!("person-monk-{}-{k}", if braid { "braid" } else { "sash" })).ok_or("no monk links: run growexport")?;
            objects.push(Object { tall: 1.0, def, paint: 0, pos: monk_at, turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
            links.push(objects.len() - 1);
        }
        strands.push(Strand::new(links, sizes, people::LINK_GAP, if braid { 4.6 } else { 4.2 }, if braid { 24.0 } else { 13.0 }));
    }
    let idle_n = people::stance_frames("monk");
    let monk_roots: Vec<[[f32; 3]; 4]> = (0..idle_n).map(|k| people::monk_roots(&people::Pose { tail: false, ..people::stance("monk", k) })).collect();
    let mut scene = Scene::new(objects, [236.0, 280.0], None, susuki::effects::Effects::new(&assets.sprites));
    scene.day = Some(0.45);
    scene.lights.push(Light { pos: [118.0, 110.0], radius: 150.0, colour: [1.0, 0.8, 0.6], strength: 0.4 });
    scene.lights.push(Light { pos: [bm[0] + 8.0, bm[1] + 4.0], radius: 26.0, colour: [0.5, 1.0, 0.9], strength: 0.9 });
    scene.focus = [118.0, 118.0];
    let turning = susuki::app::var("CAST_TURN").map_or(true, |v| v != "0");
    Ok(Setup { play: Some(Box::new(Turntable { t: 0.0, n: names.len(), turning, strands, monk_roots, spacing: app::tilted(40.0).1 })), scale: 4.0, tilt: 40.0, ..Setup::new(scene) })
}

struct Turntable {
    t: f32,
    n: usize,
    turning: bool,
    strands: Vec<Strand>,
    monk_roots: Vec<[[f32; 3]; 4]>,
    spacing: f32,
}

impl Play for Turntable {
    fn update(&mut self, scene: &mut Scene, assets: &Assets, _keys: &Keys, cam_angle: f32, dt: f32) {
        self.auto(scene, assets, cam_angle, dt);
    }
    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, _cam_angle: f32, dt: f32) {
        self.t += dt;
        if let Some(turn) = susuki::app::var("CAST_ANGLE").ok().and_then(|v| v.parse::<f32>().ok()) {
            for o in scene.objects.iter_mut().take(self.n) {
                o.turn = turn;
            }
        } else if self.turning {
            let step = (self.t / 1.2).floor() * std::f32::consts::FRAC_PI_4;
            for o in scene.objects.iter_mut().take(self.n) {
                o.turn = step;
            }
        }
        // the Monk's chains, led by her idle's roots
        let (pos, turn) = (scene.objects[6].pos, scene.objects[6].turn);
        let f = self.t * people::STANCE_FPS as f32;
        let (k, u) = (f.floor() as usize % self.monk_roots.len(), f.fract());
        let next = (k + 1) % self.monk_roots.len();
        let (sn, cs) = turn.sin_cos();
        for (st, strand) in self.strands.iter_mut().enumerate() {
            let (a, b) = (self.monk_roots[k][st], self.monk_roots[next][st]);
            let r = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u];
            strand.step(scene, [pos[0] + r[0] * cs - r[1] * sn, pos[1] + r[0] * sn + r[1] * cs, r[2]], pos, turn, self.spacing, dt);
        }
        // the eagle circles on the wing; the wand's sparks spiral up and fade out at the top
        let n = self.n;
        let gm = scene.objects[4].pos;
        let a = self.t * 1.1;
        let e = &mut scene.objects[n];
        e.pos = [gm[0] + 19.0 * a.cos(), gm[1] - 4.0 + 11.0 * a.sin()];
        e.turn = susuki::scene::facing([-a.sin(), a.cos() * 0.6]);
        e.alt = 46.0 + 3.0 * (self.t * 2.0).sin();
        let bm = scene.objects[3].pos;
        for k in 0..5 {
            let u = (self.t * 0.6 + k as f32 * 0.2).fract();
            let s = &mut scene.objects[n + 1 + k];
            let w = u * 9.0 + k as f32 * 1.3;
            s.pos = [bm[0] + 8.0 + (2.0 + 3.0 * u) * w.cos(), bm[1] + 3.0 + (1.0 + 2.0 * u) * w.sin()];
            s.alt = 14.0 + 16.0 * u;
        }
    }
    fn done(&self) -> bool {
        self.t > 1.2 * 8.0
    }
    fn report(&self, _cut: bool) -> bool {
        true
    }
    fn focus(&self) -> [f32; 2] {
        [118.0, 118.0]
    }
}

/// A strand of links (a braid, a sash) hung from a root on a figure: Verlet points, kept their gap apart, kept
/// out of the body (a post of `body` px about the figure's axis, up to `top` slices) and off the ground.
struct Strand {
    objects: Vec<usize>,
    size: Vec<f32>,
    now: Vec<[f32; 3]>,
    was: Vec<[f32; 3]>,
    gap: f32,
    body: f32,
    top: f32,
    /// A push on every link (px and slices a second squared): a blast's wind, a charge standing the hair up.
    force: [f32; 3],
    time: f32,
}

impl Strand {
    fn new(objects: Vec<usize>, size: &[f32], gap: f32, body: f32, top: f32) -> Strand {
        let n = objects.len() + 1;
        Strand { objects, size: size.to_vec(), now: vec![[0.0; 3]; n], was: vec![[0.0; 3]; n], gap, body, top, force: [0.0; 3], time: 0.0 }
    }
    fn step(&mut self, scene: &mut Scene, root: [f32; 3], axis: [f32; 2], turn: f32, spacing: f32, dt: f32) {
        if self.now[0] == [0.0; 3] {
            for (k, p) in self.now.iter_mut().enumerate() {
                *p = [root[0], root[1], root[2] - k as f32 * self.gap];
            }
            self.was = self.now.clone();
        }
        // Fluid, not jiggly (Heph 2026-12-18: "her hair still jiggles a little too much ... it needs to feel more
        // fluid"): the strand is led by where its root has been lately, not by every bob of the head; neighbouring
        // links share their speed (a thick braid is viscous), and the line of the strand is kept smooth.
        let lag = 1.0 - (-dt * 11.0).exp();
        let lead = self.now[0];
        let root = [lead[0] + (root[0] - lead[0]) * lag.max(0.6), lead[1] + (root[1] - lead[1]) * lag.max(0.6), lead[2] + (root[2] - lead[2]) * lag];
        self.now[0] = root;
        self.was[0] = root;
        // Heph 2026-12-18: "more inertia, looser chain joints. It stays too straight in low motion and spins like
        // propellers once she winds up". So: heavy links that keep their swing; the air drags the light tip more
        // than the thick root, so a spun braid trails round in a curl and droops instead of standing out like a
        // blade; the joints are a slack cord (links may close up, only never stretch); and a slow ripple runs
        // down a strand at rest.
        self.time += dt;
        let n = self.now.len() as f32;
        for k in 1..self.now.len() {
            let (p, q) = (self.now[k], self.was[k]);
            self.was[k] = p;
            let along = k as f32 / n;
            // (no made-up ripple: Heph saw the tips circling for ever in her idle; real hair comes to rest)
            let keep = 0.978 - 0.15 * along * along;
            let v = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
            // drag by the square of the speed, more toward the tip
            let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            let drag = 1.0 / (1.0 + speed * (0.015 + 0.24 * along * along));
            let g = self.force;
            self.now[k] = [
                p[0] + v[0] * keep * drag + g[0] * dt * dt,
                p[1] + v[1] * keep * drag + g[1] * dt * dt,
                p[2] + v[2] * keep * drag + (g[2] - 330.0) * dt * dt,
            ];
        }
        // viscosity: each link's step is blended toward its neighbours' steps
        let steps: Vec<[f32; 3]> = (0..self.now.len()).map(|k| [self.now[k][0] - self.was[k][0], self.now[k][1] - self.was[k][1], self.now[k][2] - self.was[k][2]]).collect();
        for k in 1..self.now.len() {
            let next = if k + 1 < steps.len() { steps[k + 1] } else { steps[k] };
            let prev = if k > 1 { steps[k - 1] } else { steps[k] };
            for j in 0..3 {
                let mean = (prev[j] + next[j]) * 0.5;
                self.now[k][j] += (mean - steps[k][j]) * 0.3;
            }
        }
        for _ in 0..3 {
            // the strand's line kept smooth: a link out of line with its neighbours is eased back between them
            for k in 1..self.now.len() - 1 {
                for j in 0..3 {
                    let mid = (self.now[k - 1][j] + self.now[k + 1][j]) * 0.5;
                    self.now[k][j] += (mid - self.now[k][j]) * 0.12;
                }
            }
            for k in 1..self.now.len() {
                let (a, b) = (self.now[k - 1], self.now[k]);
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-4);
                // a cord: pulled in when stretched, pushed out only when crumpled to under two thirds
                let f = if l > self.gap { self.gap / l } else if l < self.gap * 0.66 { self.gap * 0.66 / l } else { 1.0 };
                let mut c = [a[0] + d[0] * f, a[1] + d[1] * f, a[2] + d[2] * f];
                let (ox, oy) = (c[0] - axis[0], c[1] - axis[1]);
                let r = (ox * ox + oy * oy).sqrt().max(1e-3);
                if r < self.body && c[2] < self.top {
                    c[0] = axis[0] + ox / r * self.body;
                    c[1] = axis[1] + oy / r * self.body;
                }
                c[2] = c[2].max(self.size[k - 1]);
                self.now[k] = c;
            }
        }
        for (k, &o) in self.objects.iter().enumerate() {
            let (a, b) = (self.now[k], self.now[k + 1]);
            let m = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5];
            let obj = &mut scene.objects[o];
            obj.pos = [m[0], m[1]];
            obj.alt = (m[2] - self.size[k] - 1.0).max(0.0) * spacing;
            obj.turn = turn;
        }
    }
}

/// The Monk's kata (people::monk_kata) from three sides, her braids and sashes hung as spring chains (Heph
/// 2026-12-18: "a full chain physics pass on the monk and give me some martial arts moves").
fn monk_show(assets: &Assets) -> Result<Setup, String> {
    use susuki::scene::{Light, Motion, Object};
    let mut objects = Vec::new();
    let mut put = |id: &str, pos: [f32; 2]| -> Result<usize, String> {
        let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        objects.push(Object { tall: 1.0, def, paint: 0, pos, turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
        Ok(objects.len() - 1)
    };
    let roots: Vec<[[f32; 3]; 4]> = (0..people::KATA_FRAMES).map(|k| people::monk_roots(&people::monk_kata(k))).collect();
    let idle_n = people::stance_frames("monk");
    let idle_roots: Vec<[[f32; 3]; 4]> = (0..idle_n).map(|k| people::monk_roots(&people::Pose { tail: false, ..people::stance("monk", k) })).collect();
    let mut dancers = Vec::new();
    // the first stands in her idle; the others dance the kata, seen from the front, the quarter and the side
    for (n, face) in [0.0f32, 0.0, 0.785, -1.571].iter().enumerate() {
        let pos = [30.0 + n as f32 * 54.0, 70.0];
        let obj = put(if n == 0 { "person-monk-idle" } else { "person-monk-kata" }, pos)?;
        let mut strands = Vec::new();
        for s in 0..4 {
            let braid = s < 2;
            let sizes: &[f32] = if braid { &people::BRAID } else { &people::SASH };
            let mut links = Vec::new();
            for k in 0..sizes.len() {
                links.push(put(&format!("person-monk-{}-{k}", if braid { "braid" } else { "sash" }), pos)?);
            }
            strands.push(Strand::new(links, sizes, people::LINK_GAP, if braid { 4.6 } else { 4.2 }, if braid { 24.0 } else { 13.0 }));
        }
        dancers.push((obj, pos, *face, strands));
    }
    let mut scene = Scene::new(objects, [220.0, 120.0], None, susuki::effects::Effects::new(&assets.sprites));
    scene.day = Some(0.45);
    scene.lights.push(Light { pos: [110.0, 60.0], radius: 110.0, colour: [1.0, 0.8, 0.6], strength: 0.5 });
    scene.focus = [111.0, 46.0];
    let spacing = app::tilted(40.0).1;
    Ok(Setup { play: Some(Box::new(Kata { dancers, roots, idle_roots, t: 0.0, spacing })), scale: 4.0, tilt: 40.0, ..Setup::new(scene) })
}

struct Kata {
    dancers: Vec<(usize, [f32; 2], f32, Vec<Strand>)>,
    roots: Vec<[[f32; 3]; 4]>,
    idle_roots: Vec<[[f32; 3]; 4]>,
    t: f32,
    spacing: f32,
}

impl Play for Kata {
    fn update(&mut self, scene: &mut Scene, assets: &Assets, _keys: &Keys, cam_angle: f32, dt: f32) {
        self.auto(scene, assets, cam_angle, dt);
    }
    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, _cam_angle: f32, dt: f32) {
        self.t += dt;
        let (spin, lift) = people::kata_motion(self.t);
        // roots eased from this frame's to the next, so the strands are led smoothly, not yanked ten times a second
        let f = self.t * people::KATA_FPS;
        let (k, u) = (f.floor() as usize % self.roots.len(), f.fract());
        let next = (k + 1) % self.roots.len();
        let fi = self.t * people::STANCE_FPS as f32;
        let (ki, ui) = (fi.floor() as usize % self.idle_roots.len(), fi.fract());
        let nexti = (ki + 1) % self.idle_roots.len();
        for (n, (obj, pos, face, strands)) in self.dancers.iter_mut().enumerate() {
            let idle = n == 0;
            let (spin, lift, u) = if idle { (0.0, 0.0, ui) } else { (spin, lift, u) };
            let turn = *face + spin;
            let o = &mut scene.objects[*obj];
            o.turn = turn;
            o.alt = lift * self.spacing;
            let (sn, cs) = turn.sin_cos();
            for (s, strand) in strands.iter_mut().enumerate() {
                let (a, b) = if idle { (self.idle_roots[ki][s], self.idle_roots[nexti][s]) } else { (self.roots[k][s], self.roots[next][s]) };
                let r = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u];
                let root = [pos[0] + r[0] * cs - r[1] * sn, pos[1] + r[0] * sn + r[1] * cs, r[2] + lift];
                strand.step(scene, root, *pos, turn, self.spacing, dt);
            }
        }
    }
    fn done(&self) -> bool {
        self.t > 2.0 * people::KATA_FRAMES as f32 / people::KATA_FPS
    }
    fn report(&self, _cut: bool) -> bool {
        println!("the monk danced her kata twice in {:.1} s", self.t);
        true
    }
    fn focus(&self) -> [f32; 2] {
        [110.0, 46.0]
    }
}

/// The Black Mage casting (people::cast_kata). Heph 2026-12-18: tai chi gathers the power, it weaves and widens
/// into spinning spell circles, the effect blasts out of them; "imagine a fluid or flux field that the spell is
/// weaving, which the motes follow" ("think about how anime sequences convey energy flow"). So there is a FLUX
/// FIELD (`Spell::flux`): while he gathers, everything spirals in toward the point between his hands, wherever
/// the form carries it; when the standing circles open, the field turns into a vortex down their axis; the blast
/// is that vortex let go. Motes ride it with short tails, his hands draw ribbons through it, and lightning's
/// motes throw little arcs to their neighbours. First lightning (hair on end, robe lifting), then a cone of fire
/// (hair and robe streaming back).
fn spell_show(assets: &Assets) -> Result<Setup, String> {
    let mut objects = Vec::new();
    let spell = spell_parts(assets, &mut objects, [52.0, 70.0])?;
    let mut scene = Scene::new(objects, [240.0, 120.0], None, susuki::effects::Effects::new(&assets.sprites));
    scene.day = Some(0.45);
    scene.focus = [112.0, 46.0];
    Ok(Setup { play: Some(Box::new(spell)), scale: 4.0, tilt: 40.0, ..Setup::new(scene) })
}

fn spell_parts(assets: &Assets, objects: &mut Vec<susuki::scene::Object>, at: [f32; 2]) -> Result<Spell, String> {
    use susuki::scene::{Motion, Object};
    let mut put = |id: &str| -> Result<usize, String> {
        let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        objects.push(Object { tall: 1.0, def, paint: 0, pos: AWAY, turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
        Ok(objects.len() - 1)
    };
    let mages = [put("person-mage-cast-bolt")?, put("person-mage-cast-fire")?];
    let mut strands = Vec::new();
    for _ in 0..3 {
        let mut links = Vec::new();
        for k in 0..people::MAGE_LOCK.len() {
            links.push(put(&format!("person-mage-lock-{k}"))?);
        }
        strands.push(Strand::new(links, &people::MAGE_LOCK, 2.5, 4.6, 26.0));
    }
    let floors = [put("fx-circle")?, put("fx-circle")?, put("fx-circle")?];
    let rings = [put("fx-circle-up")?, put("fx-circle-up")?, put("fx-circle-up")?];
    let mut sparks = Vec::new();
    for _ in 0..560 {
        sparks.push(put("fx-spark")?);
    }
    let mut embers = Vec::new();
    for _ in 0..200 {
        embers.push(put("fx-ember")?);
    }
    let roots: Vec<[[f32; 3]; 5]> = (0..people::CAST_FRAMES).map(|k| people::mage_roots(&people::cast_kata(k, false))).collect();
    let spacing = app::tilted(40.0).1;
    let motes = vec![[[0.0f32; 3]; 4]; MOTES];
    let fire = Volume::new(assets, objects, [at[0] + 14.0, at[1], AXIS_Z])?;
    Ok(Spell { at, mages, strands, floors, rings, sparks, embers, roots, t: 0.0, spacing, seed: 7, motes, ribbon: Vec::new(), fire, fire_at: at, aim: 0.0 })
}

const AWAY: [f32; 2] = [-900.0, -900.0];

/// A live volume (Heph 2026-12-18: explosions "will need volumetrics and temperature/emission overlay tricks";
/// "hot works for fire, charge for lightning, blizzard density for ice"): a small grid fixed in the world, each
/// cell holding how much stuff is there and how intense it is. Every step the stuff is carried along by a flow
/// (the blast's cone, the rise of what is hot, a slow churn), thins and cools; each cell that holds enough is drawn
/// as a little cube whose colour is its intensity: white-hot at the heart, yellow, orange, red, then smoke that
/// does not shine and drifts off. The hot cubes shine (the glow picture), so the lens blooms them.
struct Volume {
    n: [usize; 3],
    /// Px a cell is across (and slices it is high).
    cell: f32,
    /// World px (z in slices) of the corner of cell 0, 0, 0.
    origin: [f32; 3],
    dense: Vec<f32>,
    heat: Vec<f32>,
    hot: Vec<usize>,
    smoke: Vec<usize>,
    time: f32,
    /// How hard the blast still drives the flow, 0..1.
    push: f32,
    /// What the intensity means: 0 heat (fire), 1 charge (lightning), 2 cold (a blizzard).
    kind: u8,
    marks: Vec<usize>,
    /// The box of cells that hold anything (lo, hi inclusive), with room for it to move: all the work is done
    /// inside it, and none at all when the volume is empty.
    live: Option<([usize; 3], [usize; 3])>,
    /// Whether its cubes are parked out of sight.
    parked: bool,
    /// Marks laid this cast: where (world px), how big, how old (s).
    laid: Vec<([f32; 2], f32, f32, u8)>,
    /// Cells that are rock, earth or wood (empty: none are): nothing flows into them, and what is blown at them
    /// piles up and splashes aside (Heph 2026-12-18: "can the bm spells be made to work physically?").
    solid: Vec<bool>,
}

impl Volume {
    fn new(assets: &Assets, objects: &mut Vec<susuki::scene::Object>, mouth: [f32; 3]) -> Result<Volume, String> {
        use susuki::scene::{Motion, Object};
        let n = [58usize, 26, 20];
        let cell = 3.0;
        let mut put = |id: &str| -> Result<usize, String> {
            let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
            objects.push(Object { tall: 1.0, def, paint: 0, pos: AWAY, turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
            Ok(objects.len() - 1)
        };
        let hot = (0..1500).map(|_| put("fx-heat")).collect::<Result<Vec<_>, _>>()?;
        let smoke = (0..600).map(|_| put("fx-smoke")).collect::<Result<Vec<_>, _>>()?;
        let marks = (0..10).map(|_| put("fx-mark")).collect::<Result<Vec<_>, _>>()?;
        let origin = [mouth[0] - 5.0 * cell, mouth[1] - n[1] as f32 * cell * 0.5, 0.0];
        Ok(Volume { n, cell, origin, dense: vec![0.0; n[0] * n[1] * n[2]], heat: vec![0.0; n[0] * n[1] * n[2]], hot, smoke, time: 0.0, push: 0.0, kind: 0, marks, laid: Vec::new(), solid: Vec::new(), live: None, parked: false })
    }
    /// A volume round someone standing at `at`, for spells that rise, fall or spread about their caster.
    fn around(assets: &Assets, objects: &mut Vec<susuki::scene::Object>, at: [f32; 2]) -> Result<Volume, String> {
        let mut v = Volume::new(assets, objects, [at[0], at[1], 0.0])?;
        v.n = [44, 44, 22];
        v.origin = [at[0] - 22.0 * v.cell, at[1] - 22.0 * v.cell, 0.0];
        v.dense = vec![0.0; 44 * 44 * 22];
        v.heat = vec![0.0; 44 * 44 * 22];
        Ok(v)
    }
    fn at(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.n[1] + y) * self.n[0] + x
    }
    /// The volume goes with its caster to a new place, `by` px from the old: what still hung in it is let go.
    fn carry(&mut self, by: [f32; 2]) {
        if by[0] == 0.0 && by[1] == 0.0 {
            return;
        }
        self.origin[0] += by[0];
        self.origin[1] += by[1];
        self.dense.iter_mut().for_each(|d| *d = 0.0);
        self.heat.iter_mut().for_each(|d| *d = 0.0);
        self.push = 0.0;
        self.laid.clear();
    }
    /// Says which cells are solid: `is(p)` for a cell's middle (px, px, slices above the volume's floor).
    fn walls(&mut self, is: &dyn Fn([f32; 3]) -> bool) {
        let (n, cell, o) = (self.n, self.cell, self.origin);
        self.solid = vec![false; n[0] * n[1] * n[2]];
        for z in 0..n[2] {
            for y in 0..n[1] {
                for x in 0..n[0] {
                    let i = self.at(x, y, z);
                    self.solid[i] = is([o[0] + (x as f32 + 0.5) * cell, o[1] + (y as f32 + 0.5) * cell, (z as f32 + 0.5) * cell]);
                }
            }
        }
    }
    /// Whether the place `p` (px, px, slices) is inside something solid.
    fn wall(&self, p: [f32; 3]) -> bool {
        if self.solid.is_empty() {
            return false;
        }
        let c = [(p[0] - self.origin[0]) / self.cell, (p[1] - self.origin[1]) / self.cell, (p[2] - self.origin[2]) / self.cell];
        (0..3).all(|j| c[j] >= 0.0 && c[j] < self.n[j] as f32) && self.solid[self.at(c[0] as usize, c[1] as usize, c[2] as usize)]
    }
    /// The cells a source of this kind fills, about its middle `m` (in cells).
    fn source_box(&self, kind: u8, m: [f32; 3]) -> ([usize; 3], [usize; 3]) {
        let n = self.n;
        let c = [(m[0].max(0.0) as usize).min(n[0] - 1), (m[1].max(0.0) as usize).min(n[1] - 1), (m[2].max(0.0) as usize).min(n[2] - 1)];
        if kind >= 3 {
            ([c[0].saturating_sub(8), c[1].saturating_sub(8), 0], [(c[0] + 8).min(n[0] - 1), (c[1] + 8).min(n[1] - 1), (c[2] + 2).min(n[2] - 1)])
        } else {
            ([c[0], c[1].saturating_sub(4), c[2].saturating_sub(4)], [c[0] + 3, c[1] + 4, c[2] + 4])
        }
    }
    /// A field read between cells (cells' own units); nothing outside.
    fn read(&self, f: &[f32], p: [f32; 3]) -> f32 {
        let q = [p[0] - 0.5, p[1] - 0.5, p[2] - 0.5];
        let c = [q[0].floor(), q[1].floor(), q[2].floor()];
        let t = [q[0] - c[0], q[1] - c[1], q[2] - c[2]];
        let mut sum = 0.0;
        for k in 0..8 {
            let (dx, dy, dz) = (k & 1, k >> 1 & 1, k >> 2);
            let (x, y, z) = (c[0] as i32 + dx as i32, c[1] as i32 + dy as i32, c[2] as i32 + dz as i32);
            if x < 0 || y < 0 || z < 0 || x >= self.n[0] as i32 || y >= self.n[1] as i32 || z >= self.n[2] as i32 {
                continue;
            }
            let w = (if dx == 1 { t[0] } else { 1.0 - t[0] }) * (if dy == 1 { t[1] } else { 1.0 - t[1] }) * (if dz == 1 { t[2] } else { 1.0 - t[2] });
            sum += f[self.at(x as usize, y as usize, z as usize)] * w;
        }
        sum
    }
    /// One step. `source`: the blast's mouth (world px, z slices) while it is firing along +x.
    fn become_kind(&mut self, kind: u8) {
        self.kind = kind;
        self.dense.iter_mut().for_each(|d| *d = 0.0);
        self.heat.iter_mut().for_each(|d| *d = 0.0);
        self.live = None;
    }
    /// Charge left in the air where a bolt passed (world px, z slices).
    fn charge(&mut self, p: [f32; 3], much: f32) {
        if self.kind != 1 {
            self.become_kind(1);
        }
        let c = [(p[0] - self.origin[0]) / self.cell, (p[1] - self.origin[1]) / self.cell, (p[2] - self.origin[2]) / self.cell];
        if c[0] < 0.0 || c[1] < 0.0 || c[2] < 0.0 || c[0] >= self.n[0] as f32 || c[1] >= self.n[1] as f32 || c[2] >= self.n[2] as f32 {
            return;
        }
        let c = [c[0] as usize, c[1] as usize, c[2] as usize];
        self.reach(c, c);
        let i = self.at(c[0], c[1], c[2]);
        self.dense[i] = self.dense[i].max(much);
        self.heat[i] = 1.0;
    }
    /// Widens the live box to hold these cells and two more all round.
    fn reach(&mut self, lo: [usize; 3], hi: [usize; 3]) {
        let n = self.n;
        let (lo, hi) = ([lo[0].saturating_sub(2), lo[1].saturating_sub(2), lo[2].saturating_sub(2)], [(hi[0] + 2).min(n[0] - 1), (hi[1] + 2).min(n[1] - 1), (hi[2] + 2).min(n[2] - 1)]);
        self.live = Some(match self.live {
            Some((a, b)) => ([a[0].min(lo[0]), a[1].min(lo[1]), a[2].min(lo[2])], [b[0].max(hi[0]), b[1].max(hi[1]), b[2].max(hi[2])]),
            None => (lo, hi),
        });
    }
    /// A mark on the ground, unless one lies near already.
    fn mark(&mut self, at: [f32; 2], size: f32) {
        if susuki::app::var("MARKS").is_err() && self.laid.len() < self.marks.len() && self.laid.iter().all(|m| (m.0[0] - at[0]).powi(2) + (m.0[1] - at[1]).powi(2) > 196.0) {
            self.laid.push((at, size, 0.0, self.kind));
        }
    }
    fn step(&mut self, dt: f32, kind: u8, source: Option<[f32; 3]>, mouth: [f32; 3]) {
        // the last spell's smoke hangs on until the next one is let go
        if kind != self.kind && source.is_some() {
            self.become_kind(kind);
        }
        let kind = self.kind;
        for m in &mut self.laid {
            m.2 += dt;
        }
        self.laid.retain(|m| m.2 < 9.0);
        self.time += dt;
        self.push = if source.is_some() { 1.0 } else { self.push * (-dt * 2.2).exp() };
        let (n, cell) = (self.n, self.cell);
        let m = [(mouth[0] - self.origin[0]) / cell, (mouth[1] - self.origin[1]) / cell, (mouth[2] - self.origin[2]) / cell];
        if source.is_some() {
            let (a, b) = self.source_box(kind, m);
            self.reach(a, b);
        }
        let Some((la, lb)) = self.live else { return };
        let (old_d, old_h) = (self.dense.clone(), self.heat.clone());
        let t = self.time;
        let mut still: Option<([usize; 3], [usize; 3])> = None;
        for z in la[2]..=lb[2] {
            for y in la[1]..=lb[1] {
                for x in la[0]..=lb[0] {
                    let p = [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5];
                    let i = self.at(x, y, z);
                    let hot = old_h[i];
                    // the flow here, in cells a second: the blast down its cone and fanning out of it, the hot
                    // rising, everything churning
                    let ahead = (p[0] - m[0]).max(0.0);
                    let (ry, rz) = (p[1] - m[1], p[2] - m[2]);
                    let r = (ry * ry + rz * rz).sqrt();
                    let cone = 3.0 + 0.26 * ahead;
                    let inside = (2.2 * (1.0 - r / (cone * 1.7))).clamp(0.0, 1.0);
                    let run = self.push * if kind == 2 { 44.0 } else { 56.0 } * inside * (-ahead / 60.0).exp().max(0.15);
                    let fan = run * 0.3 / (ahead + 4.0);
                    let churn = [
                        2.4 * (p[1] * 0.7 + t * 3.1).sin() * (p[2] * 0.5 - t * 2.0).cos(),
                        3.0 * (p[0] * 0.45 + t * 2.3 + p[2] * 0.6).sin(),
                        2.6 * (p[0] * 0.38 - t * 2.9 + p[1] * 0.55).cos(),
                    ];
                    // fire rises once the blast lets go of it; cold sinks and spreads; charge just shivers
                    let lift = match kind {
                        0 => (9.0 * hot + 1.2) * (1.0 - 0.85 * self.push),
                        1 => 0.0,
                        _ => -3.5 * (1.0 - 0.8 * self.push),
                    };
                    let mut v = [run + churn[0], ry * fan + churn[1], rz * fan + churn[2] + lift];
                    if !self.solid.is_empty() {
                        if self.solid[i] {
                            self.dense[i] = 0.0;
                            self.heat[i] = 0.0;
                            continue;
                        }
                        // up against a wall the blast cannot go on: it stops, wells up the face and spills round
                        let ahead_solid = (1..=2).any(|k| x + k < n[0] && self.solid[self.at(x + k, y, z)]);
                        if ahead_solid {
                            let side = if (y + z) % 2 == 0 { 1.0 } else { -1.0 };
                            v = [churn[0] * 0.3 - 1.0, v[1] + side * run * 0.55, v[2] + run * 0.45];
                        }
                    }
                    if kind >= 3 {
                        // round a caster: everything turns about the upright through her
                        let (ax, ay) = (p[0] - m[0], p[1] - m[1]);
                        let rr = (ax * ax + ay * ay).sqrt().max(0.3);
                        let (ox, oy) = (ax / rr, ay / rr);
                        let calm = [churn[0] * 0.4, churn[1] * 0.4, churn[2] * 0.3];
                        v = match kind {
                            // light: dust in a shaft, sinking slowly and easing outward at the ground
                            3 => {
                                let out = 2.0 + 5.0 * (1.0 - (p[2] / 4.0).min(1.0));
                                [ox * out - oy * 2.0 + calm[0], oy * out + ox * 2.0 + calm[1], -3.0 + calm[2]]
                            }
                            // dark: it pours out along the ground in arms that wind as they go, and hugs it
                            4 => {
                                let arm = 0.55 + 0.45 * (ay.atan2(ax) * 5.0 + t * 1.3 + rr * 0.35).sin();
                                let out = (5.0 + 20.0 * self.push) * (-rr / 16.0).exp() * arm;
                                [ox * out - oy * 5.0 + churn[0], oy * out + ox * 5.0 + churn[1], -5.0 + churn[2] * 0.5]
                            }
                            // life: it rises, turning about her like a vine up a pole
                            5 => {
                                let turn = 11.0 * rr / (rr + 3.0);
                                let keep = (5.5 - rr) * 0.8;
                                [-oy * turn + ox * keep + calm[0], ox * turn + oy * keep + calm[1], 8.0 + calm[2]]
                            }
                            // water: up the middle while she pours, over at the top, and down all round
                            _ => {
                                // up in a wall round her, wheeling, while she pours; over the top and down outside
                                let top = m[2] + 12.0;
                                if rr < 7.2 && p[2] < top {
                                    let keep = (5.4 - rr) * 3.0;
                                    [ox * keep - oy * 12.0 + calm[0], oy * keep + ox * 12.0 + calm[1], 30.0 * self.push - 22.0 * (1.0 - self.push)]
                                } else {
                                    let over = if p[2] >= top - 2.0 { 14.0 } else { 5.0 };
                                    [ox * over + calm[0], oy * over + calm[1], if p[2] >= top { -4.0 } else { -22.0 }]
                                }
                            }
                        };
                    }
                    let from = [p[0] - v[0] * dt, p[1] - v[1] * dt, p[2] - v[2] * dt];
                    let d = self.read(&old_d, from);
                    let h = self.read(&old_h, from);
                    // it thins, and cools faster where it is thin (the edges go red, then dark)
                    let (thin, cool) = match kind {
                        0 => (0.55, 0.9 + 1.6 * (1.0 - d.min(1.0))),
                        1 => (5.0, 4.0),
                        2 => (0.5, 0.7),
                        3 => (1.3, 0.5),
                        4 => (0.45, 0.9),
                        5 => (1.0, 0.8),
                        // (water is gone when it lands)
                        _ => (if z == 0 { 5.0 } else { 0.7 }, 0.6),
                    };
                    self.dense[i] = d * (-dt * thin).exp();
                    self.heat[i] = h * (-dt * cool).exp();
                    if self.dense[i] < 0.02 {
                        self.dense[i] = 0.0;
                        self.heat[i] = 0.0;
                    } else {
                        still = Some(match still {
                            Some((a, b)) => ([a[0].min(x), a[1].min(y), a[2].min(z)], [b[0].max(x), b[1].max(y), b[2].max(z)]),
                            None => ([x, y, z], [x, y, z]),
                        });
                    }
                }
            }
        }
        self.live = None;
        if let Some((a, b)) = still {
            self.reach(a, b);
        }
        if source.is_some() && kind >= 3 {
            let (a, b) = self.source_box(kind, m);
            self.reach(a, b);
            for z in a[2]..=b[2] {
                for y in a[1]..=b[1] {
                    for x in a[0]..=b[0] {
                        let (ax, ay) = (x as f32 + 0.5 - m[0], y as f32 + 0.5 - m[1]);
                        let rr = (ax * ax + ay * ay).sqrt();
                        let flick = 0.7 + 0.3 * (t * 17.0 + (x * 3 + y * 5 + z * 7) as f32).sin();
                        // where each kind wells up: a shaft from her halo down; a ring at her feet; the ground
                        // under her; a spring at her feet
                        // (life and water come up in two arms that wheel round her, so she is seen between them)
                        let arms = ((ay.atan2(ax) * 2.0 - t * if kind == 6 { 7.0 } else { 3.0 }).sin() - 0.25).max(0.0);
                        let much = match kind {
                            3 => if rr > 2.0 && rr < 4.6 { 0.5 * flick } else { 0.0 },
                            4 => if z <= 1 && rr > 2.5 && rr < 5.5 { 1.25 * flick } else { 0.0 },
                            5 => if z <= 1 && rr > 3.5 && rr < 7.5 { 1.2 * arms * flick } else { 0.0 },
                            _ => if z <= 2 && rr > 4.2 && rr < 6.6 { 1.5 * arms * flick } else { 0.0 },
                        };
                        if much > 0.0 {
                            let i = self.at(x, y, z);
                            self.dense[i] = self.dense[i].max(much);
                            self.heat[i] = 1.0;
                        }
                    }
                }
            }
        } else if let Some(_) = source {
            let (a, b) = self.source_box(kind, m);
            self.reach(a, b);
            // the mouth: a ball of white-hot stuff, uneven so the cone flickers
            for dz in -4i32..=4 {
                for dy in -4i32..=4 {
                    for dx in 0i32..=3 {
                        let (x, y, z) = (m[0] as i32 + dx, m[1] as i32 + dy, m[2] as i32 + dz);
                        let r = ((dy * dy + dz * dz) as f32).sqrt();
                        if r > 4.2 || x < 0 || y < 0 || z < 0 || x >= n[0] as i32 || y >= n[1] as i32 || z >= n[2] as i32 {
                            continue;
                        }
                        let i = self.at(x as usize, y as usize, z as usize);
                        let flick = 0.75 + 0.25 * ((t * 23.0 + (dy * 3 + dz * 5) as f32).sin());
                        self.dense[i] = self.dense[i].max((1.3 - r * 0.16) * flick);
                        self.heat[i] = 1.0;
                    }
                }
            }
            if kind == 0 || kind == 2 {
                let reach = 24.0 + (self.time * 37.0 % 5.0).floor() * 26.0;
                let wob = ((self.time * 13.0).sin()) * (4.0 + reach * 0.08);
                self.mark([mouth[0] + reach, mouth[1] + wob], 0.7 + reach / 110.0);
            }
        }
    }
    /// Shows the volume: `kind` 0 fire. Cells too thin to see are left out, and the pools are shared out from
    /// the densest down if there are more cells than cubes.
    fn draw(&self, scene: &mut Scene, spacing: f32) {
        let (mut hi, mut si) = (0, 0);
        let hash = |a: usize, s: u32| -> f32 {
            let mut h = (a as u32).wrapping_mul(0x9E37_79B9) ^ s.wrapping_mul(0x85EB_CA6B);
            h ^= h >> 15;
            h = h.wrapping_mul(0x2C1B_3C6D);
            h ^= h >> 12;
            (h & 0xFFFF) as f32 / 65536.0
        };
        let tick = (self.time * 12.0) as u32;
        // what is drawn is the fields under a 3D gaussian blur (Heph 2026-12-18), so a body of flame, smoke or
        // mist has a soft skin and smooth bands of colour, not the grain of single cells
        let Some((la, lb)) = self.live else {
            if !self.parked {
                for &o in self.hot.iter().chain(&self.smoke) {
                    scene.objects[o].pos = AWAY;
                }
            }
            return self.draw_marks(scene);
        };
        let (soft_d, soft_h) = (self.blurred(&self.dense, la, lb), self.blurred(&self.heat, la, lb));
        for z in la[2]..=lb[2] {
            for y in la[1]..=lb[1] {
                for x in la[0]..=lb[0] {
                    let i = self.at(x, y, z);
                    // the region has no walls to see (Heph 2026-12-18: "not have such a sharp cube edge"): what
                    // nears its sides or top thins away over the last fifth, the corners rounded off
                    let edge = {
                        let u = [(x as f32 + 0.5) / self.n[0] as f32 * 2.0 - 1.0, (y as f32 + 0.5) / self.n[1] as f32 * 2.0 - 1.0, (z as f32 + 0.5) / self.n[2] as f32];
                        let r = (u[0].powi(4) + u[1].powi(4) + u[2].powi(4)).sqrt().sqrt();
                        let e = ((1.0 - r) / 0.22 + (hash(i, 77) - 0.5) * 0.5).clamp(0.0, 1.0);
                        e * e * (3.0 - 2.0 * e)
                    };
                    if edge <= 0.0 {
                        continue;
                    }
                    let (d, h) = (soft_d[i] * edge, soft_h[i] * (0.5 + 0.5 * edge));
                    if d < 0.11 {
                        continue;
                    }
                    let p = [self.origin[0] + (x as f32 + 0.5) * self.cell, self.origin[1] + (y as f32 + 0.5) * self.cell, (z as f32 + 0.2) * self.cell];
                    let jit = [(hash(i, tick) - 0.5) * 3.0, (hash(i, tick + 99) - 0.5) * 3.0];
                    // what a cell shows as: a glowing cube of some paint, a puff that does not glow, or nothing
                    let ragged = hash(i, tick / 2 + 7);
                    let glow: Option<usize> = match self.kind {
                        0 if h > 0.14 => Some(if h > 0.8 { 0 } else if h > 0.6 { 1 } else if h > 0.4 { 2 } else if h > 0.25 { 3 } else { 4 }),
                        1 if h > 0.14 => Some(if h > 0.6 { 5 } else if h > 0.3 { 6 } else { 7 }),
                        2 if h > 0.14 => Some(if h > 0.55 && d > 0.7 { 8 } else { 9 }),
                        // light: sparse dust, gold, white where it is thickest (a shaft one can see into)
                        3 if ragged < d * 0.18 => Some(if ragged < 0.03 { 0 } else { 10 }),
                        // dark: a few violet glints where it wells up, the rest is shadow
                        4 if h > 0.75 && ragged < 0.12 => Some(if ragged < 0.05 { 11 } else { 12 }),
                        // life: motes of green and lime, thinning as they climb
                        5 if ragged < d * 0.35 => Some(if h > 0.6 { 14 } else { 13 }),
                        // water: a body of it, foam where it is thrown hardest
                        6 if d > 0.55 || ragged < d * 0.8 => Some(if ragged < 0.3 { 16 } else { 15 }),
                        _ => None,
                    };
                    let puff: Option<usize> = match self.kind {
                        0 if d > 0.2 && hash(i, tick / 6 + 3) < 0.4 + d => Some((d < 0.45) as usize),
                        2 if d > 0.2 && hash(i, tick / 6 + 3) < 0.4 + d => Some(1),
                        4 if d > 0.16 && hash(i, tick / 6 + 3) < 0.35 + d => Some(2),
                        _ => None,
                    };
                    if let Some(paint) = glow {
                        // thin flame is ragged: not every cell of it shows, and which ones changes
                        if self.kind < 3 && d < 0.5 && ragged > d * 2.2 || hi >= self.hot.len() {
                            continue;
                        }
                        let o = &mut scene.objects[self.hot[hi]];
                        hi += 1;
                        o.paint = paint;
                        o.pos = [p[0] + jit[0], p[1] + jit[1]];
                        o.alt = p[2] * spacing;
                        o.scale = if self.kind == 3 || self.kind == 5 { 0.6 } else { (0.7 + 0.8 * d).min(1.6) };
                    } else if let (Some(paint), true) = (puff, si < self.smoke.len()) {
                        let o = &mut scene.objects[self.smoke[si]];
                        si += 1;
                        o.paint = paint;
                        o.pos = [p[0] + jit[0], p[1] + jit[1]];
                        o.alt = p[2] * spacing;
                        o.scale = (0.8 + 1.1 * d).min(1.8);
                    }
                }
            }
        }
        for &o in &self.hot[hi..] {
            scene.objects[o].pos = AWAY;
        }
        for &o in &self.smoke[si..] {
            scene.objects[o].pos = AWAY;
        }
        self.draw_marks(scene);
    }
    fn draw_marks(&self, scene: &mut Scene) {
        for (k, &o) in self.marks.iter().enumerate() {
            let ob = &mut scene.objects[o];
            match self.laid.get(k) {
                Some(&(at, size, age, kind)) => {
                    ob.pos = at;
                    ob.paint = (kind == 2) as usize;
                    ob.scale = size * (age * 4.0).min(1.0) * ((9.0 - age) / 2.0).clamp(0.0, 1.0);
                    ob.turn = k as f32 * 1.7;
                }
                None => ob.pos = AWAY,
            }
        }
    }
    /// A field under a gaussian blur in all three directions (two passes of 1 2 1 each way: sigma about a cell).
    fn blurred(&self, f: &[f32], la: [usize; 3], lb: [usize; 3]) -> Vec<f32> {
        let n = self.n;
        let step = [1usize, n[0], n[0] * n[1]];
        let mut a = f.to_vec();
        let mut b = f.to_vec();
        for _ in 0..2 {
            for axis in 0..3 {
                for z in la[2]..=lb[2] {
                    for y in la[1]..=lb[1] {
                        for x in la[0]..=lb[0] {
                            let i = (z * n[1] + y) * n[0] + x;
                            let k = [x, y, z][axis];
                            let lo = if k > 0 { a[i - step[axis]] } else { 0.0 };
                            let hi = if k + 1 < n[axis] { a[i + step[axis]] } else { 0.0 };
                            b[i] = (lo + 2.0 * a[i] + hi) * 0.25;
                        }
                    }
                }
                std::mem::swap(&mut a, &mut b);
            }
        }
        a
    }
    /// How much heat there is, and where its middle is (world px): for the light it throws.
    fn glow(&self) -> (f32, [f32; 2]) {
        let (mut sum, mut cx, mut cy) = (0.0, 0.0, 0.0);
        let Some((la, lb)) = self.live else { return (0.0, [self.origin[0], self.origin[1]]) };
        for z in la[2]..=lb[2] {
            for y in la[1]..=lb[1] {
                for x in la[0]..=lb[0] {
                    let h = self.heat[self.at(x, y, z)] * self.dense[self.at(x, y, z)].min(1.0);
                    sum += h;
                    cx += h * x as f32;
                    cy += h * y as f32;
                }
            }
        }
        if sum < 1e-3 {
            return (0.0, [self.origin[0], self.origin[1]]);
        }
        (sum, [self.origin[0] + cx / sum * self.cell, self.origin[1] + cy / sum * self.cell])
    }
}
const MOTES: usize = 84;
/// The height (slices) of the standing circles' middle: the spell's axis.
const AXIS_Z: f32 = 20.0;

struct Spell {
    at: [f32; 2],
    mages: [usize; 2],
    strands: Vec<Strand>,
    floors: [usize; 3],
    rings: [usize; 3],
    sparks: Vec<usize>,
    embers: Vec<usize>,
    roots: Vec<[[f32; 3]; 5]>,
    t: f32,
    spacing: f32,
    seed: u32,
    /// Each mote: where it is, and where it was the last three steps (its tail). World px, z in slices.
    motes: Vec<[[f32; 3]; 4]>,
    /// Where his two hands have lately been.
    ribbon: Vec<[[f32; 3]; 2]>,
    /// The fire he lets go, as a live volume: it burns on, cools and smokes after the blast is over.
    fire: Volume,
    /// Where he stood when the volume was last placed.
    fire_at: [f32; 2],
    /// Which way the spell goes, as a turn from screen right (the spell is made along +x and turned about him
    /// afterwards: `aimed`).
    aim: f32,
}

impl Spell {
    fn rnd(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }
    /// The flux at `p`: `focus` = the point between his hands; `channel` 0..1 = how far the field has turned from
    /// "spiral in to the hands" to "vortex down the circles' axis"; `blast` = let go.
    fn flux(p: [f32; 3], focus: [f32; 3], channel: f32, blast: bool, axis_y: f32) -> [f32; 3] {
        // gathering: in toward the focus, faster the nearer (a sink), wheeling about the upright through it
        let d = [focus[0] - p[0], focus[1] - p[1], focus[2] - p[2]];
        let r = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(0.5);
        let rh = (d[0] * d[0] + d[1] * d[1]).sqrt().max(0.5);
        let pull = 20.0 + 420.0 / (r + 5.0);
        let wheel = 70.0 * (rh / (rh + 6.0));
        let gather = [d[0] / r * pull - d[1] / rh * wheel, d[1] / r * pull + d[0] / rh * wheel, d[2] / r * pull * 0.8];
        // channelling: along +x, wound round the axis, drawn in to a throat that widens with distance (a cone)
        let (ay, az) = (p[1] - axis_y, p[2] - AXIS_Z);
        let ra = (ay * ay + az * az).sqrt().max(0.5);
        let ahead = (p[0] - focus[0]).max(0.0);
        let throat = 2.5 + if blast { 0.2 * ahead } else { 0.04 * ahead };
        let squeeze = (throat - ra) * 9.0;
        let wind = if blast { 150.0 } else { 110.0 };
        let run = if blast { 230.0 } else { 60.0 + 1.2 * ahead };
        let vortex = [run, ay / ra * squeeze - az / ra * wind, az / ra * squeeze + ay / ra * wind];
        // behind his hands the vortex still has to be reached: head for the focus first
        let k = if p[0] < focus[0] - 2.0 { channel * 0.25 } else { channel };
        [gather[0] * (1.0 - k) + vortex[0] * k, gather[1] * (1.0 - k) + vortex[1] * k, gather[2] * (1.0 - k) + vortex[2] * k]
    }
}

impl Play for Spell {
    fn update(&mut self, scene: &mut Scene, assets: &Assets, _keys: &Keys, cam_angle: f32, dt: f32) {
        self.auto(scene, assets, cam_angle, dt);
    }
    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, _cam_angle: f32, dt: f32) {
        scene.lights.clear();
        self.step(scene, dt);
    }
    fn done(&self) -> bool {
        self.t > 2.0 * people::CAST_FRAMES as f32 / people::CAST_FPS
    }
    fn report(&self, _cut: bool) -> bool {
        println!("the black mage cast lightning, then fire, in {:.1} s", self.t);
        true
    }
    fn focus(&self) -> [f32; 2] {
        [112.0, 46.0]
    }
}

impl Spell {
    fn step(&mut self, scene: &mut Scene, dt: f32) {
        use susuki::scene::Light;
        #[allow(non_snake_case)]
        let MAGE_AT = self.at;
        let at = self.at;
        self.t += dt;
        let span = people::CAST_FRAMES as f32 / people::CAST_FPS;
        let kind = [1u8, 0, 2][(self.t / span) as usize % 3];
        let fire = kind != 1;
        let t = self.t % span;
        let [wake, open, blast, end] = people::CAST_TIMES;
        let paint = (kind == 0) as usize;
        // he faces +x (screen right)
        let turn = -std::f32::consts::FRAC_PI_2;
        for (n, &m) in self.mages.iter().enumerate() {
            let o = &mut scene.objects[m];
            o.pos = if n == fire as usize { MAGE_AT } else { AWAY };
            o.turn = turn;
        }
        let blasting = t >= blast && t < end;
        let live = t >= wake && t < end + 0.4;
        let fade = if t < end { 1.0 } else { (1.0 - (t - end) / 0.4).max(0.0) };
        let power = ((t - wake) / (blast - wake)).clamp(0.0, 1.0) * fade;
        let channel = ((t - open) / 0.35).clamp(0.0, 1.0);
        // the pose's anchors, eased between frames, carried into the world
        let f = t * people::CAST_FPS;
        let (k, u) = (f.floor() as usize % self.roots.len(), f.fract());
        let next = (k + 1) % self.roots.len();
        let (sn, cs) = turn.sin_cos();
        let (ra, rb) = (self.roots[k], self.roots[next]);
        let world = |s: usize| {
            let (a, b) = (ra[s], rb[s]);
            let r = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u];
            [MAGE_AT[0] + r[0] * cs - r[1] * sn, MAGE_AT[1] + r[0] * sn + r[1] * cs, r[2]]
        };
        let hands = [world(3), world(4)];
        let mut focus = [(hands[0][0] + hands[1][0]) * 0.5 + 3.0, (hands[0][1] + hands[1][1]) * 0.5, (hands[0][2] + hands[1][2]) * 0.5];
        // once the circles open the focus is the first circle's middle
        let mouth0 = [MAGE_AT[0] + 16.0, MAGE_AT[1], AXIS_Z];
        for j in 0..3 {
            focus[j] += (mouth0[j] - focus[j]) * channel;
        }
        // hair: lightning stands it up and shivers it, fire's backwash streams it out behind him; while he
        // gathers it is drawn a little toward the focus, like everything else
        for s in 0..3 {
            let root = world(s);
            let jit = [self.rnd() - 0.5, self.rnd() - 0.5];
            let to = [focus[0] - root[0], focus[1] - root[1]];
            self.strands[s].force = if fire {
                if blasting { [-1500.0, jit[1] * 900.0, 330.0] } else { [to[0] * 9.0 * power, to[1] * 9.0 * power, 140.0 * power] }
            } else if blasting {
                [jit[0] * 1600.0 - 150.0, jit[1] * 1600.0, 620.0]
            } else {
                [jit[0] * 300.0 * power + to[0] * 6.0 * power, jit[1] * 300.0 * power + to[1] * 6.0 * power, 330.0 * power]
            };
            self.strands[s].step(scene, root, MAGE_AT, turn, self.spacing, dt);
        }
        // the circles under him: three, nested, turning against each other, waking one after another and beating
        // with the spell; a last ring races outward when it is let go
        let beat = 1.0 + 0.06 * (self.t * 9.0).sin() * power;
        for (n, &fl) in self.floors.iter().enumerate() {
            let on = ((power - n as f32 * 0.22) / 0.4).clamp(0.0, 1.0);
            let o = &mut scene.objects[fl];
            o.paint = paint;
            let shock = n == 2 && blasting;
            let su = ((t - blast) / 0.45).clamp(0.0, 1.0);
            o.pos = if on > 0.0 && !(shock && su >= 1.0) { MAGE_AT } else { AWAY };
            o.scale = if shock { 1.3 + 1.5 * su } else { (0.35 + 0.45 * n as f32) * on * on * (3.0 - 2.0 * on) * beat };
            o.turn = self.t * (1.0 + 4.0 * power) * if n % 2 == 0 { 1.0 } else { -1.6 };
        }
        // the circles standing before his hands, each bigger and further, snapping open one after another
        let mut mouth = [MAGE_AT[0] + 18.0, MAGE_AT[1]];
        for (n, &r) in self.rings.iter().enumerate() {
            let born = open + n as f32 * 0.17;
            let g = ((t - born) / 0.22).clamp(0.0, 1.0);
            // overshoot as it opens
            let grow = (g + 0.35 * (g * std::f32::consts::PI).sin()) * if t < end { 1.0 } else { (1.0 - (t - end) / 0.35).max(0.0) };
            let o = &mut scene.objects[r];
            o.paint = paint;
            o.turn = turn;
            o.scale = (0.5 + 0.35 * n as f32) * grow * (1.0 + 0.1 * (self.t * 30.0 + n as f32).sin() * blasting as u8 as f32);
            let x = MAGE_AT[0] + 16.0 + n as f32 * 9.0;
            o.pos = if grow > 0.0 { [x, MAGE_AT[1]] } else { AWAY };
            o.alt = ((AXIS_Z - 16.5 * o.scale).max(0.0)) * self.spacing;
            mouth = [x + 3.0, MAGE_AT[1]];
        }
        let colour = if kind == 0 { [1.0, 0.55, 0.2] } else { [0.5, 0.85, 1.0] };
        scene.lights.push(Light { pos: [focus[0], focus[1]], radius: 36.0 + 30.0 * power, colour, strength: 1.7 * power });
        let (sparks, embers) = (self.sparks.clone(), self.embers.clone());
        for &o in sparks.iter().chain(&embers) {
            scene.objects[o].pos = AWAY;
        }
        // every glowing speck is a spark of the spell's colour
        let mut n = 0;
        let spacing = self.spacing;
        let mut dot = |scene: &mut Scene, p: [f32; 3], scale: f32| {
            if n < sparks.len() && p[2] >= 0.0 {
                let o = &mut scene.objects[sparks[n]];
                o.paint = paint;
                o.pos = [p[0], p[1]];
                o.alt = p[2] * spacing;
                o.scale = scale;
                n += 1;
            }
        };
        // his hands draw ribbons through the air while he weaves
        if live && t < blast {
            self.ribbon.push(hands);
            if self.ribbon.len() > 26 {
                self.ribbon.remove(0);
            }
        } else if !self.ribbon.is_empty() {
            self.ribbon.remove(0);
        }
        let len = self.ribbon.len();
        for (j, h) in self.ribbon.clone().iter().enumerate() {
            let age = j as f32 / len.max(1) as f32;
            for hand in h {
                dot(scene, [hand[0] + 2.0, hand[1], hand[2]], (0.5 + 1.1 * age) * power.max(0.3));
            }
        }
        // the motes: born at the rim of the big circle and out of the air about him, carried by the flux
        let count = ((power * 1.6).min(1.0) * MOTES as f32) as usize;
        for m in 0..MOTES {
            if !live || (fire && t >= blast) {
                self.motes[m] = [[0.0, 0.0, -1.0]; 4];
                continue;
            }
            let mut p = self.motes[m][0];
            let dead = p[2] < 0.0;
            let gone = p[0] > self.at[0] + 186.0 || ((p[0] - focus[0]).powi(2) + (p[1] - focus[1]).powi(2) + (p[2] - focus[2]).powi(2) < 9.0 && channel < 0.5);
            if dead || gone {
                if m >= count || t >= end {
                    self.motes[m] = [[0.0, 0.0, -1.0]; 4];
                    continue;
                }
                let a = self.rnd() * std::f32::consts::TAU;
                let r = 26.0 + self.rnd() * 22.0;
                let z = if m % 3 == 0 { 1.0 } else { self.rnd() * 44.0 };
                p = [MAGE_AT[0] + r * a.cos(), MAGE_AT[1] + r * a.sin() * 0.85, z];
                self.motes[m] = [p; 4];
            }
            // two half steps (the field is tight near the focus)
            for _ in 0..2 {
                let v = Spell::flux(p, focus, channel, blasting, at[1]);
                p = [p[0] + v[0] * dt * 0.5, p[1] + v[1] * dt * 0.5, (p[2] + v[2] * dt * 0.5).max(0.5)];
            }
            let was = self.motes[m];
            self.motes[m] = [p, was[0], was[1], was[2]];
            for (j, q) in self.motes[m].iter().enumerate() {
                dot(scene, *q, [1.25, 0.9, 0.65, 0.45][j]);
            }
        }
        if !fire && live {
            // lightning: little arcs jump between motes that pass close, and from the motes nearest him to his
            // robes; each lives a frame or two
            let pts: Vec<[f32; 3]> = self.motes.iter().map(|m| m[0]).filter(|p| p[2] >= 0.0).collect();
            let mut made = 0;
            for a in 0..pts.len() {
                if made >= 16 {
                    break;
                }
                let b = (a + 1 + (self.rnd() * 5.0) as usize) % pts.len();
                let (p, q) = (pts[a], pts[b]);
                let d = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
                if !(3.0..20.0).contains(&d) || self.rnd() > 0.5 {
                    continue;
                }
                made += 1;
                let steps = (d / 1.8) as usize + 1;
                let bow = [(self.rnd() - 0.5) * 5.0, (self.rnd() - 0.5) * 5.0, (self.rnd() - 0.5) * 6.0];
                for s in 0..=steps {
                    let w = s as f32 / steps as f32;
                    let arch = (w * std::f32::consts::PI).sin();
                    let jag = [(self.rnd() - 0.5) * 1.6, (self.rnd() - 0.5) * 1.6, (self.rnd() - 0.5) * 1.6];
                    dot(scene, [p[0] + (q[0] - p[0]) * w + bow[0] * arch + jag[0], p[1] + (q[1] - p[1]) * w + bow[1] * arch + jag[1], p[2] + (q[2] - p[2]) * w + bow[2] * arch + jag[2]], 0.7);
                }
            }
            for _ in 0..(power * 10.0) as usize {
                let a = self.rnd() * std::f32::consts::TAU;
                let z = self.rnd() * 30.0;
                dot(scene, [MAGE_AT[0] + 6.5 * a.cos(), MAGE_AT[1] + 6.5 * a.sin() * 0.8, z], 0.8);
            }
            if blasting {
                // the bolt: a thick trunk down the axis, forks leaving it and forking again, all redrawn each
                // frame; and the far end burns white
                let flash = 0.6 + 0.4 * self.rnd();
                scene.lights.push(Light { pos: [mouth[0] + 60.0, mouth[1]], radius: 130.0, colour: [0.7, 0.9, 1.0], strength: 2.8 * flash });
                let mut forks: Vec<([f32; 3], f32, f32, f32)> = vec![([mouth[0], mouth[1], AXIS_Z], 0.0, 0.0, 1.9)];
                let mut done = 0;
                while let Some((mut p, mut dy, mut dz, thick)) = forks.pop() {
                    done += 1;
                    while p[0] < self.at[0] + 180.0 {
                        if self.rnd() < 0.3 {
                            dy = dy * 0.3 + (self.rnd() - 0.5) * 3.4;
                            dz = dz * 0.3 + (self.rnd() - 0.5) * 3.0;
                        }
                        if thick > 0.8 && done < 9 && self.rnd() < 0.05 {
                            forks.push((p, dy + (self.rnd() - 0.5) * 3.0, dz + (self.rnd() - 0.5) * 2.4, thick * 0.55));
                        }
                        p = [p[0] + 2.0, p[1] + dy, (p[2] + dz).clamp(1.0, 46.0)];
                        // a thin fork dies out
                        if thick < 0.7 && self.rnd() < 0.04 {
                            break;
                        }
                        // the bolt goes to ground in the first rock, bank or trunk in its way
                        if self.fire.wall(p) {
                            for _ in 0..6 {
                                dot(scene, [p[0] - 2.0 + (self.rnd() - 0.5) * 9.0, p[1] + (self.rnd() - 0.5) * 9.0, (p[2] + (self.rnd() - 0.5) * 9.0).max(1.0)], thick * 0.8);
                            }
                            self.fire.charge([p[0] - 3.0, p[1], p[2]], 1.0);
                            break;
                        }
                        dot(scene, p, thick);
                        if thick > 1.2 {
                            self.fire.charge(p, 0.6);
                        }
                    }
                }
            }
        }
        // the cone of fire is a live volume: fed at the mouth while he blasts, burning, cooling and smoking after
        let source = (fire && blasting).then_some([mouth[0], mouth[1], AXIS_Z]);
        let m = [mouth[0], mouth[1], AXIS_Z];
        self.fire.step(dt.min(0.034), kind, source, m);
        if susuki::app::var("FIRE_DEBUG").is_ok() && (self.t * 60.0) as usize % 10 == 0 {
            let f = &self.fire;
            let far = (0..f.n[0]).rev().find(|&x| (0..f.n[1]).any(|y| (0..f.n[2]).any(|z| f.dense[f.at(x, y, z)] > 0.2)));
            eprintln!("T {:.2} t {:.2} kind {} src {} push {:.2} far {:?} glow {:.1} laid {} m {:?}", self.t, t, kind, source.is_some(), f.push, far, f.glow().0, f.laid.len(), m);
        }
        self.fire.draw(scene, self.spacing);
        let (heat, mid) = self.fire.glow();
        if heat > 2.0 {
            let flick = 0.85 + 0.15 * self.rnd();
            let colour = [[1.0, 0.62, 0.24], [0.7, 0.9, 1.0], [0.62, 0.84, 1.0]][self.fire.kind as usize];
            let strength = (heat / 120.0).min(1.0) * if self.fire.kind == 0 { 2.8 } else { 1.5 } * flick;
            scene.lights.push(Light { pos: mid, radius: 70.0 + (heat * 0.25).min(80.0), colour, strength });
        }
    }
}

/// The White Mage's casting beside the Black Mage's (Heph 2026-12-18: the same aesthetic saying different
/// things: his motes look and move like embers and sparks, hers like petals, snowflakes and fireflies). The same
/// three beats on the same clock. Her flux is slow and soft: while she prays the petals drift down and wind
/// gently in toward a halo over her head; when she lifts the crook a pillar of rings rises to meet it; when she
/// opens her arms the field turns over into a fountain, up the middle, out and softly down all round her.
struct Bless {
    at: [f32; 2],
    mage: usize,
    strands: Vec<Strand>,
    floor: usize,
    halo: usize,
    pillar: Vec<usize>,
    petals: Vec<usize>,
    roots: Vec<[[f32; 3]; 3]>,
    t: f32,
    spacing: f32,
    seed: u32,
    motes: Vec<[f32; 3]>,
    /// The body of the spell: dust in a shaft of light, shadow pouring along the ground, life rising, water.
    vol: Volume,
    /// Only this spell (0 Bless, 1 Fear, 2 Heal, 3 Cleanse), or all four in turn.
    only: Option<usize>,
    /// Where she stood when the volume was last placed.
    vol_at: [f32; 2],
}

impl Bless {
    fn parts(assets: &Assets, objects: &mut Vec<susuki::scene::Object>, at: [f32; 2]) -> Result<Bless, String> {
        use susuki::scene::{Motion, Object};
        let mut put = |id: &str| -> Result<usize, String> {
            let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
            objects.push(Object { tall: 1.0, def, paint: 0, pos: AWAY, turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
            Ok(objects.len() - 1)
        };
        let mage = put("person-bless-cast")?;
        let mut strands = Vec::new();
        for _ in 0..2 {
            let mut links = Vec::new();
            for k in 0..people::BLESS_BRAID.len() {
                links.push(put(&format!("person-bless-braid-{k}"))?);
            }
            strands.push(Strand::new(links, &people::BLESS_BRAID, people::LINK_GAP, 4.6, 24.0));
        }
        let (floor, halo) = (put("fx-circle")?, put("fx-circle")?);
        let mut pillar = Vec::new();
        for _ in 0..6 {
            pillar.push(put("fx-circle")?);
        }
        let mut petals = Vec::new();
        for _ in 0..130 {
            petals.push(put("fx-petal")?);
        }
        let roots = (0..people::CAST_FRAMES).map(|k| people::bless_roots(&people::bless_kata(k))).collect();
        let n = petals.len();
        let vol = Volume::around(assets, objects, at)?;
        let only = susuki::app::var("WM_SPELL").ok().and_then(|v| v.parse().ok());
        Ok(Bless { at, mage, strands, floor, halo, pillar, petals, roots, t: 0.0, spacing: app::tilted(40.0).1, seed: 99, motes: vec![[0.0, 0.0, -1.0]; n], vol, only, vol_at: at })
    }
    fn rnd(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }
    fn step(&mut self, scene: &mut Scene, dt: f32) {
        use susuki::scene::Light;
        self.t += dt;
        let span = people::CAST_FRAMES as f32 / people::CAST_FPS;
        let t = self.t % span;
        let [wake, open, blast, end] = people::CAST_TIMES;
        let at = self.at;
        // Bless (light), Fear (dark), Heal (life), Cleanse (water), in turn (Heph 2026-12-18)
        let spell = self.only.unwrap_or((self.t / span) as usize % 4) % 4;
        let ring = [4, 5, 6, 7][spell];
        scene.objects[self.mage].pos = at;
        let live = t >= wake && t < end + 0.8;
        let fade = if t < end { 1.0 } else { (1.0 - (t - end) / 0.8).max(0.0) };
        let power = ((t - wake) / (blast - wake)).clamp(0.0, 1.0) * fade;
        let pour = ((t - blast) / 0.5).clamp(0.0, 1.0) * fade;
        let f = t * people::CAST_FPS;
        let (k, u) = (f.floor() as usize % self.roots.len(), f.fract());
        let next = (k + 1) % self.roots.len();
        let (ra, rb) = (self.roots[k], self.roots[next]);
        let world = |s: usize| {
            let (a, b) = (ra[s], rb[s]);
            [at[0] + a[0] + (b[0] - a[0]) * u, at[1] + a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u]
        };
        let crown = world(2);
        let focus = [crown[0], crown[1], crown[2] + 6.0];
        // her braids float up and out a little as the power comes, and settle slowly
        for s in 0..2 {
            let out = if s == 0 { -1.0 } else { 1.0 };
            self.strands[s].force = [out * 90.0 * power, 0.0, (200.0 + 150.0 * pour) * power];
            self.strands[s].step(scene, world(s), at, 0.0, self.spacing, dt);
        }
        // one wide circle under her, turning slowly; a halo over her head; a pillar of rings rising between them
        let soft = power * power * (3.0 - 2.0 * power);
        let o = &mut scene.objects[self.floor];
        o.paint = ring;
        o.pos = if power > 0.0 { at } else { AWAY };
        o.scale = (0.3 + 0.8 * soft) * (1.0 + 0.5 * pour);
        o.turn = self.t * 0.5;
        let o = &mut scene.objects[self.halo];
        o.paint = ring;
        o.pos = if power > 0.0 { [focus[0], focus[1]] } else { AWAY };
        o.scale = 0.16 + 0.3 * soft + 0.1 * pour;
        o.alt = focus[2] * self.spacing;
        o.turn = -self.t * 0.8;
        let rise = ((t - open) / (blast - open)).clamp(0.0, 1.0) * fade;
        for (n, &r) in self.pillar.clone().iter().enumerate() {
            let w = (n as f32 / 6.0 + self.t * 0.35).fract();
            let o = &mut scene.objects[r];
            o.paint = ring;
            o.pos = if rise > 0.0 { at } else { AWAY };
            o.alt = w * focus[2] * rise * self.spacing;
            o.scale = (0.5 - 0.3 * w) * rise;
            o.turn = self.t * 0.6 + n as f32;
        }
        // a warm light that swells and never flickers
        let colour = [[1.0, 0.92, 0.75], [0.6, 0.32, 1.0], [0.62, 1.0, 0.6], [0.5, 0.8, 1.0]][spell];
        let dim = if spell == 1 { 0.45 } else { 1.0 };
        scene.lights.push(Light { pos: at, radius: (40.0 + 40.0 * pour) * dim, colour, strength: (0.5 * power + 0.4 * pour) * dim });
        // the body of it, on the volume
        let pouring = t >= blast && t < end;
        let well = [at[0], at[1], if spell == 0 { focus[2] } else { 2.0 }];
        self.vol.step(dt.min(0.034), 3 + spell as u8, pouring.then_some(well), well);
        self.vol.draw(scene, self.spacing);
        // the petals
        let count = ((power * 1.5).min(1.0) * self.petals.len() as f32) as usize;
        for m in 0..self.petals.len() {
            let obj = self.petals[m];
            if !live {
                self.motes[m] = [0.0, 0.0, -1.0];
                scene.objects[obj].pos = AWAY;
                continue;
            }
            let mut p = self.motes[m];
            let d = [focus[0] - p[0], focus[1] - p[1], focus[2] - p[2]];
            let r = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(0.5);
            let rh = ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2)).sqrt().max(0.5);
            let landed = match spell {
                2 => p[2] > 46.0,
                1 => rh > 58.0,
                _ => p[2] <= 0.6 && rh > 12.0,
            };
            let spent = p[2] < 0.0 || (pour < 0.05 && r < 3.0) || (pour >= 0.05 && landed);
            if spent {
                if m >= count || t >= end {
                    self.motes[m] = [0.0, 0.0, -1.0];
                    scene.objects[obj].pos = AWAY;
                    continue;
                }
                let a = self.rnd() * std::f32::consts::TAU;
                p = if pour > 0.05 && spell == 2 {
                    // out of the ground round her
                    let r0 = 7.0 + self.rnd() * 9.0;
                    [at[0] + r0 * a.cos(), at[1] + r0 * a.sin(), 0.8]
                } else if pour > 0.05 && spell == 1 {
                    // from her feet
                    [at[0] + 6.0 * a.cos(), at[1] + 6.0 * a.sin(), 1.0 + self.rnd() * 5.0]
                } else if pour > 0.05 {
                    // out of the halo
                    [focus[0] + (self.rnd() - 0.5) * 3.0, focus[1] + (self.rnd() - 0.5) * 3.0, focus[2]]
                } else {
                    let r0 = 14.0 + self.rnd() * 30.0;
                    [at[0] + r0 * a.cos(), at[1] + r0 * a.sin() * 0.85, 30.0 + self.rnd() * 22.0]
                };
            }
            // flutter: each petal rocks from side to side on its own beat as it goes
            let h = m as f32 * 0.618_034;
            let rock = (self.t * (2.0 + (h.fract()) * 1.5) + h * 9.0).sin();
            let v = if pour < 0.05 {
                // drift down, winding slowly in toward the halo
                let pull = 9.0 + 60.0 / (r + 6.0);
                let dh = (d[0] * d[0] + d[1] * d[1]).sqrt().max(0.5);
                [d[0] / r * pull - d[1] / dh * 12.0 + rock * 7.0, d[1] / r * pull + d[0] / dh * 12.0, d[2] / r * pull * 0.6 - 3.0]
            } else {
                let (ox, oy) = ((p[0] - at[0]) / rh, (p[1] - at[1]) / rh);
                match spell {
                    // fear: ash driven out low along the ground, winding
                    1 => [ox * 38.0 - oy * 14.0 + rock * 10.0, oy * 38.0 + ox * 14.0, (2.0 - p[2]) * 2.0 + rock * 3.0],
                    // heal: leaves climbing round her
                    2 => {
                        let keep = (11.0 + 3.0 * rock - rh) * 1.5;
                        [ox * keep - oy * 30.0, oy * keep + ox * 30.0, 13.0]
                    }
                    // cleanse: drops thrown up and out, falling fast
                    3 => {
                        let out = 30.0 * (1.0 - (rh / 40.0).min(1.0));
                        [ox * out, oy * out, -26.0 - 0.2 * rh]
                    }
                    // bless: the fountain: flung out from the halo, then falling slowly, rocking, all round her
                    _ => {
                        let out = 34.0 * (1.0 - (rh / 60.0).min(1.0));
                        [ox * out - oy * 8.0 + rock * 8.0, oy * out + ox * 8.0, -9.0 - 0.15 * rh]
                    }
                }
            };
            p = [p[0] + v[0] * dt, p[1] + v[1] * dt, (p[2] + v[2] * dt).max(0.5)];
            self.motes[m] = p;
            let o = &mut scene.objects[obj];
            o.paint = [m % 3, 3, if m % 4 == 0 { 2 } else { 4 }, if m % 3 == 0 { 1 } else { 5 }][spell];
            o.pos = [p[0], p[1]];
            o.alt = p[2] * self.spacing;
            o.turn = h * 6.0 + self.t * (0.6 + rock * 0.4);
            o.phase = h;
            o.scale = 1.0;
        }
    }
}

struct Duet {
    spell: Spell,
    bless: Bless,
}

fn duet_show(assets: &Assets) -> Result<Setup, String> {
    let mut objects = Vec::new();
    let bless = Bless::parts(assets, &mut objects, [64.0, 62.0])?;
    let spell = spell_parts(assets, &mut objects, [52.0, 196.0])?;
    let mut scene = Scene::new(objects, [240.0, 250.0], None, susuki::effects::Effects::new(&assets.sprites));
    scene.day = Some(0.45);
    scene.focus = [112.0, 106.0];
    Ok(Setup { play: Some(Box::new(Duet { spell, bless })), scale: 4.0, tilt: 40.0, ..Setup::new(scene) })
}

impl Play for Duet {
    fn update(&mut self, scene: &mut Scene, assets: &Assets, _keys: &Keys, cam_angle: f32, dt: f32) {
        self.auto(scene, assets, cam_angle, dt);
    }
    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, _cam_angle: f32, dt: f32) {
        scene.lights.clear();
        self.bless.step(scene, dt);
        if scene.glow.is_none() && susuki::app::var("GLOW").map_or(true, |v| v != "0") {
            scene.glow = Some(Box::default());
        }
        self.spell.step(scene, dt);
    }
    fn done(&self) -> bool {
        self.spell.t > 2.0 * people::CAST_FRAMES as f32 / people::CAST_FPS
    }
    fn report(&self, _cut: bool) -> bool {
        println!("the white mage and the black mage cast side by side for {:.1} s", self.spell.t);
        true
    }
    fn focus(&self) -> [f32; 2] {
        [112.0, 106.0]
    }
}

/// The Red Mage's moves (people::red_kata) seen from the front quarter and the side: stomps that throw dust and
/// shake the ground, a block that takes a hit in a burst of sparks, a chop, and an aura.
fn red_show(assets: &Assets) -> Result<Setup, String> {
    use susuki::scene::{Motion, Object};
    let mut objects = Vec::new();
    let mut put = |id: &str, pos: [f32; 2], turn: f32| -> Result<usize, String> {
        let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        objects.push(Object { tall: 1.0, def, paint: 0, pos, turn, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
        Ok(objects.len() - 1)
    };
    let side = -std::f32::consts::FRAC_PI_2;
    let who = [(put("person-red-kata", [60.0, 70.0], side)?, [60.0f32, 70.0f32], side), (put("person-red-kata", [170.0, 70.0], -0.6)?, [170.0, 70.0], -0.6)];
    let floors = [put("fx-circle", AWAY, 0.0)?, put("fx-circle", AWAY, 0.0)?];
    let mut bits = Vec::new();
    for _ in 0..120 {
        bits.push(put("fx-ember", AWAY, 0.0)?);
    }
    let mut scene = Scene::new(objects, [240.0, 120.0], None, susuki::effects::Effects::new(&assets.sprites));
    scene.day = Some(0.45);
    scene.focus = [118.0, 46.0];
    let spacing = app::tilted(40.0).1;
    Ok(Setup { play: Some(Box::new(Red { who, floors, bits, t: 0.0, spacing })), scale: 4.0, tilt: 40.0, ..Setup::new(scene) })
}

struct Red {
    who: [(usize, [f32; 2], f32); 2],
    floors: [usize; 2],
    bits: Vec<usize>,
    t: f32,
    spacing: f32,
}

impl Play for Red {
    fn update(&mut self, scene: &mut Scene, assets: &Assets, _keys: &Keys, cam_angle: f32, dt: f32) {
        self.auto(scene, assets, cam_angle, dt);
    }
    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, _cam_angle: f32, dt: f32) {
        use susuki::scene::Light;
        self.t += dt;
        let span = people::RED_FRAMES as f32 / people::RED_FPS;
        let t = self.t % span;
        let [s1, s2, hit, chop, a0, a1] = people::RED_TIMES;
        scene.lights.clear();
        for &b in &self.bits {
            scene.objects[b].pos = AWAY;
        }
        let hash = |n: usize, k: f32| ((n as f32 * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs();
        let mut n = 0;
        // the ground jumps when a foot or the blade lands
        let jolt = [s1, s2, chop].iter().map(|&at| if t >= at && t < at + 0.25 { (1.0 - (t - at) / 0.25) * ((t - at) * 80.0).cos() } else { 0.0 }).sum::<f32>();
        scene.focus = [118.0, 46.0 + 2.5 * jolt];
        for (w, &(obj, home, turn)) in self.who.iter().enumerate() {
            // each stomp carries her a step forward; she walks back to her mark as the loop closes
            let fwd = [-turn.sin(), turn.cos()];
            let step = |at: f32| ((t - at + 0.2) / 0.2).clamp(0.0, 1.0);
            let back = 1.0 - ((t - a1) / (span - a1)).clamp(0.0, 1.0);
            let gone = (step(s1) * 7.0 + step(s2) * 7.0 + ((t - chop + 0.1) / 0.1).clamp(0.0, 1.0) * 5.0) * back;
            let pos = [home[0] + fwd[0] * gone, home[1] + fwd[1] * gone];
            scene.objects[obj].pos = pos;
            let right = [fwd[1], -fwd[0]];
            // dust rings from the stomps and the chop
            for (j, &(at, sidew, out)) in [(s1, 3.0f32, 4.0f32), (s2, -3.0, 4.0), (chop, 0.0, 14.0)].iter().enumerate() {
                let u = (t - at) / 0.55;
                if !(0.0..1.0).contains(&u) {
                    continue;
                }
                let c = [pos[0] + right[0] * sidew + fwd[0] * out, pos[1] + right[1] * sidew + fwd[1] * out];
                for q in 0..14 {
                    let a = q as f32 / 14.0 * std::f32::consts::TAU + hash(q, j as f32);
                    let r = (4.0 + 16.0 * (1.0 - (1.0 - u) * (1.0 - u))) * (0.7 + 0.5 * hash(q, 3.0));
                    let o = &mut scene.objects[self.bits[n]];
                    o.paint = 2;
                    o.pos = [c[0] + r * a.cos(), c[1] + r * a.sin() * 0.8];
                    o.alt = (1.0 + 7.0 * u * hash(q, 5.0)) * self.spacing;
                    o.scale = (1.0 + 1.4 * u) * (1.0 - u * u).max(0.05);
                    n += 1;
                }
            }
            // the block: a burst of sparks off the board, and she does not move
            let u = (t - hit) / 0.35;
            if (0.0..1.0).contains(&u) {
                let c = [pos[0] + fwd[0] * 11.0, pos[1] + fwd[1] * 11.0];
                scene.lights.push(Light { pos: c, radius: 60.0, colour: [1.0, 0.9, 0.6], strength: 2.5 * (1.0 - u) });
                for q in 0..12 {
                    let a = (hash(q, 9.0) - 0.5) * 2.4;
                    let d = 22.0 * u * (0.5 + hash(q, 11.0));
                    let o = &mut scene.objects[self.bits[n]];
                    o.paint = 1;
                    o.pos = [c[0] + fwd[0] * d * a.cos() + right[0] * d * a.sin(), c[1] + fwd[1] * d * a.cos() + right[1] * d * a.sin()];
                    o.alt = (16.0 + (hash(q, 13.0) - 0.4) * 30.0 * u) * self.spacing;
                    o.scale = 0.9 * (1.0 - u);
                    n += 1;
                }
            }
            // the aura: a red-gold circle burning under her, flames climbing round her, the light pulsing
            let on = ((t - a0) / 0.3).clamp(0.0, 1.0) * (1.0 - ((t - a1) / 0.3).clamp(0.0, 1.0));
            let fl = &mut scene.objects[self.floors[w]];
            fl.paint = 3;
            fl.pos = if on > 0.0 { pos } else { AWAY };
            fl.scale = 0.5 + 0.7 * on;
            fl.turn = -self.t * 3.0;
            if on > 0.0 {
                scene.lights.push(Light { pos, radius: 70.0, colour: [1.0, 0.45, 0.25], strength: (1.6 + 0.5 * (self.t * 14.0).sin()) * on });
                for q in 0..16 {
                    let a = q as f32 * 2.4 + self.t * 1.5;
                    let up = (self.t * 1.3 + hash(q, 17.0)).fract();
                    let r = 11.0 - 5.0 * up;
                    let o = &mut scene.objects[self.bits[n]];
                    o.paint = 3;
                    o.pos = [pos[0] + r * a.cos(), pos[1] + r * a.sin() * 0.8];
                    o.alt = up * 46.0 * self.spacing;
                    o.scale = (1.3 - up) * on;
                    n += 1;
                }
            }
        }
    }
    fn done(&self) -> bool {
        self.t > 2.0 * people::RED_FRAMES as f32 / people::RED_FPS
    }
    fn report(&self, _cut: bool) -> bool {
        println!("the red mage stomped, blocked, struck and stood in {:.1} s", self.t);
        true
    }
    fn focus(&self) -> [f32; 2] {
        [118.0, 46.0]
    }
}

/// The Red Mage casting in the world (Heph 2026-12-18: "a red mage casting Shield (an earth spell), Smite (a fire
/// spell), and Heroism (a light spell)"; then: "Red mage effects should mostly look like buffs/channeled smites
/// rather than projected casts"). One pass of her moves is all three, each on what she carries:
/// SHIELD: "their shield grows a diamond shell that extends in a half bubble (128px diameter) that fades at the
/// edges": crystal creeps over the board at her stomps, and at the block it swells into a faceted half bubble
/// over her (a dome: Heph, "Dome is correct"), thickest overhead and thinning to nothing at the rim.
/// SMITE: "their sword lights on fire and then they make a melee attack": the blade catches as the shell lets
/// go, burns through the wind-up, and the chop drags a burning crescent down to a burst where it lands.
/// HEROISM: where her aura burned she stands in a shaft of gold.
struct RedCast {
    at: [f32; 2],
    obj: usize,
    floor: usize,
    bits: Vec<usize>,
    /// Cubes of the diamond shell, and the directions (unit, forward = +x) they sit in: (dir, edge of a facet,
    /// facet, a fixed random number).
    shell: Vec<usize>,
    /// Glowing cubes for the edges between its facets.
    rim: Vec<usize>,
    gem: Vec<([f32; 3], bool, usize, f32)>,
    /// Cubes of the blade's fire.
    flame: Vec<usize>,
    /// Her right hand, blade tip and board middle in each frame of her moves.
    roots: Vec<[[f32; 3]; 3]>,
    /// Cubes of the gold aura.
    aura: Vec<usize>,
    t: f32,
    spacing: f32,
    /// Played one move at a time: only this one's magic shows (0 Shield, 1 Smite, 2 Heroism).
    only: Option<usize>,
}

impl RedCast {
    const BUBBLE: f32 = 64.0;
    fn parts(assets: &Assets, objects: &mut Vec<susuki::scene::Object>, at: [f32; 2]) -> Result<RedCast, String> {
        use susuki::scene::{Motion, Object};
        let mut put = |id: &str| -> Result<usize, String> {
            let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
            objects.push(Object { tall: 1.0, def, paint: 0, pos: AWAY, turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
            Ok(objects.len() - 1)
        };
        let obj = put("person-red-kata")?;
        let floor = put("fx-circle")?;
        let bits = (0..110).map(|_| put("fx-ember")).collect::<Result<Vec<_>, _>>()?;
        let shell = (0..1000).map(|_| put("fx-gem")).collect::<Result<Vec<_>, _>>()?;
        let rim = (0..700).map(|_| put("fx-heat")).collect::<Result<Vec<_>, _>>()?;
        let flame = (0..260).map(|_| put("fx-heat")).collect::<Result<Vec<_>, _>>()?;
        // the shell: points spread evenly over the forward half of a ball, cut like a gem into flat facets (each
        // point belongs to the nearest of a few dozen facet middles; where two facets meet is an edge)
        let fib = |k: usize, n: usize| -> [f32; 3] {
            let z = 1.0 - 2.0 * (k as f32 + 0.5) / n as f32;
            let r = (1.0 - z * z).sqrt();
            let a = k as f32 * 2.399_963;
            [r * a.cos(), r * a.sin(), z]
        };
        let facets: Vec<[f32; 3]> = (0..28).map(|k| fib(k, 28)).collect();
        let hash = |n: usize, k: f32| ((n as f32 * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs();
        let mut gem = Vec::new();
        let total = 5200;
        for k in 0..total {
            let d = fib(k, total);
            if d[0] < 0.0 {
                continue;
            }
            let (mut best, mut d1, mut d2) = (0, 9.0f32, 9.0f32);
            for (j, f) in facets.iter().enumerate() {
                let q = (d[0] - f[0]).powi(2) + (d[1] - f[1]).powi(2) + (d[2] - f[2]).powi(2);
                if q < d1 {
                    d2 = d1;
                    d1 = q;
                    best = j;
                } else if q < d2 {
                    d2 = q;
                }
            }
            gem.push((d, d2.sqrt() - d1.sqrt() < 0.045, best, hash(k, 31.0)));
        }
        let roots = (0..people::RED_FRAMES).map(|k| people::red_roots(&people::red_kata(k))).collect();
        let aura = (0..230).map(|_| put("fx-heat")).collect::<Result<Vec<_>, _>>()?;
        Ok(RedCast { at, obj, floor, bits, shell, rim, gem, flame, roots, aura, t: 0.0, spacing: app::tilted(40.0).1, only: None })
    }
    /// Where she stands now (each stomp and the chop carry her forward; she walks back as the loop closes).
    fn pos(&self) -> [f32; 2] {
        let span = people::RED_FRAMES as f32 / people::RED_FPS;
        let t = self.t % span;
        let [s1, s2, _, chop, _, a1] = people::RED_TIMES;
        let step = |at: f32| ((t - at + 0.2) / 0.2).clamp(0.0, 1.0);
        let back = 1.0 - ((t - a1) / (span - a1)).clamp(0.0, 1.0);
        let gone = (step(s1) * 7.0 + step(s2) * 7.0 + ((t - chop + 0.1) / 0.1).clamp(0.0, 1.0) * 5.0) * back;
        [self.at[0] + gone, self.at[1]]
    }
    /// A point of her pose (0 hand, 1 blade tip, 2 board) at frame `f` of her moves, in the world (z in slices).
    fn root(&self, f: f32, s: usize, pos: [f32; 2]) -> [f32; 3] {
        let n = self.roots.len();
        let (k, u) = (f.floor() as usize % n, f.fract());
        let (a, b) = (self.roots[k][s], self.roots[(k + 1) % n][s]);
        let r = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u];
        // she faces +x: the sheet's forward (+y) is the world's +x
        [pos[0] + r[1], pos[1] - r[0], r[2]]
    }
    /// How big the bubble is now (px), and how much of it there is, 0..1.
    fn bubble(&self) -> (f32, f32) {
        let span = people::RED_FRAMES as f32 / people::RED_FPS;
        let t = self.t % span;
        let [s1, s2, hit, ..] = people::RED_TIMES;
        let ease = |u: f32| {
            let u = u.clamp(0.0, 1.0);
            u * u * (3.0 - 2.0 * u)
        };
        // crystal over the board at the stomps, the swell as she sinks into the block (it overshoots and settles)
        let creep = 0.6 * ease((t - s1) / 0.3) + 0.4 * ease((t - s2) / 0.3);
        let g = ((t - (hit - 0.42)) / 0.34).clamp(0.0, 1.0);
        let swell = ease(g) * (1.0 + 0.5 * (1.0 - g) * g);
        let r = 12.0 * creep + (Self::BUBBLE - 12.0) * swell + 5.0 * ease((t - hit - 0.45) / 0.5);
        let there = creep.min(1.0) * (1.0 - ease((t - hit - 0.45) / 0.5)) * self.only.map_or(1.0, |k| (k == 0) as u8 as f32);
        (r, there)
    }
    fn step(&mut self, scene: &mut Scene, dt: f32) {
        use susuki::scene::Light;
        self.t += dt;
        let span = people::RED_FRAMES as f32 / people::RED_FPS;
        let t = self.t % span;
        let [s1, s2, hit, chop, a0, a1] = people::RED_TIMES;
        for &b in &self.bits {
            scene.objects[b].pos = AWAY;
        }
        let hash = |n: usize, k: f32| ((n as f32 * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs();
        let mut n = 0;
        // she faces +x
        let pos = self.pos();
        let o = &mut scene.objects[self.obj];
        o.pos = pos;
        o.turn = -std::f32::consts::FRAC_PI_2;
        let f = t * people::RED_FPS;
        let (hand, tip, board) = (self.root(f, 0, pos), self.root(f, 1, pos), self.root(f, 2, pos));
        // dust from under each stomp
        for (j, &(at, side)) in [(s1, -3.0f32), (s2, 3.0)].iter().enumerate() {
            let u = (t - at) / 0.55;
            if (0.0..1.0).contains(&u) {
                for q in 0..12 {
                    let b = q as f32 / 12.0 * std::f32::consts::TAU + hash(q, j as f32);
                    let d = (4.0 + 14.0 * (1.0 - (1.0 - u) * (1.0 - u))) * (0.7 + 0.5 * hash(q, 3.0));
                    if n < self.bits.len() {
                        let o = &mut scene.objects[self.bits[n]];
                        o.paint = 2;
                        o.pos = [pos[0] + 3.0 + d * b.cos(), pos[1] + side + d * b.sin() * 0.8];
                        o.alt = (1.0 + 7.0 * u * hash(q, 5.0)) * self.spacing;
                        o.scale = (1.0 + 1.4 * u) * (1.0 - u * u).max(0.05);
                        n += 1;
                    }
                }
            }
        }
        // SHIELD: the diamond shell on and before her board
        let (r, there) = self.bubble();
        let (mut si, mut ri) = (0, 0);
        if there > 0.0 && r > 1.0 {
            // a small shell needs fewer of the points; the blow on it runs out from the middle as a white ring
            let share = ((r / Self::BUBBLE).powi(2) * 1.15).min(1.0);
            // it starts on the board and, as it swells, comes to stand over her with its foot on the ground
            let grown = ((r - 12.0) / (Self::BUBBLE - 12.0)).clamp(0.0, 1.0);
            let mid = [board[0] + (pos[0] + 4.0 - board[0]) * grown, board[1] + (pos[1] - board[1]) * grown, board[2] * 0.6 * (1.0 - grown)];
            let ring = (t - hit) / 0.32;
            // one facet after another catches the light
            let glint = (self.t * 7.0) as usize % 28;
            for (j, &(d, edge, facet, rnd)) in self.gem.iter().enumerate() {
                // a dome over her (Heph 2026-12-18: "Dome is correct"): the stored half ball's axis stands up
                let (up, dx, dy) = (d[0], d[1], d[2]);
                let z = mid[2] + r * up;
                if z < 0.5 || hash(j, 41.0) > share {
                    continue;
                }
                // thickest overhead, thinning to nothing at the rim on the ground; edges outlast the faces
                let w = up;
                // (each face of the gem has its own lustre: some nearly clear, some milky)
                let lustre = 0.15 + 0.5 * hash(facet, 71.0);
                let keep = if edge { (w * 1.9).min(1.0) * 0.8 } else if facet == glint { 0.7 * w } else { (w * 1.5 - 0.12).clamp(0.0, 1.0) * lustre } * there;
                if rnd > keep {
                    continue;
                }
                // (the blow lands on its front and the ring runs back over the dome)
                let struck = (0.0..1.3).contains(&ring) && ((1.0 - dx) * 0.5 - ring).abs() < 0.035;
                // edges, the face that is catching the light and the ring of a blow shine; the faces do not
                let shine = struck || edge || facet == glint && rnd < 0.4 * keep;
                let (pool, k) = if shine { (&self.rim, &mut ri) } else { (&self.shell, &mut si) };
                if *k >= pool.len() {
                    continue;
                }
                let o = &mut scene.objects[pool[*k]];
                *k += 1;
                o.paint = if shine { if struck || !edge || rnd < 0.3 * keep { 8 } else if facet % 3 == 0 { 15 } else { 9 } } else { [1, 0, 1, 2, 1, 3, 0][facet % 7] };
                o.pos = [mid[0] + r * dx, mid[1] + r * dy];
                o.alt = z * self.spacing;
                o.scale = if shine { 0.75 + 0.45 * w } else { 0.6 + 0.6 * w };
            }
            let flash = if (0.0..1.0).contains(&ring) { 1.0 - ring } else { 0.0 };
            scene.lights.push(Light { pos: [mid[0], mid[1]], radius: 30.0 + r, colour: [0.7, 0.92, 1.0], strength: (0.2 + 0.2 * r / Self::BUBBLE + 1.2 * flash) * there });
            // chips of it thrown off where the blow lands
            if (0.0..1.0).contains(&ring) {
                for q in 0..12 {
                    let a = (hash(q, 9.0) - 0.5) * 2.6;
                    let dd = 20.0 * ring * (0.5 + hash(q, 11.0));
                    if n < self.bits.len() {
                        let o = &mut scene.objects[self.bits[n]];
                        o.paint = 7;
                        o.pos = [mid[0] + r + dd * a.cos(), mid[1] + dd * a.sin()];
                        o.alt = (board[2] + (hash(q, 13.0) - 0.4) * 30.0 * ring).max(1.0) * self.spacing;
                        o.scale = 0.9 * (1.0 - ring);
                        n += 1;
                    }
                }
            }
        }
        for &o in self.shell[si..].iter().chain(&self.rim[ri..]) {
            scene.objects[o].pos = AWAY;
        }
        // SMITE: the blade catches as the shell lets go, burns through the wind-up and the blow, and gutters out
        let lit = ((t - (hit + 0.4)) / 0.35).clamp(0.0, 1.0) * (1.0 - ((t - chop - 0.5) / 0.4).clamp(0.0, 1.0)) * self.only.map_or(1.0, |k| (k == 1) as u8 as f32);
        let mut fi = 0;
        let tick = (self.t * 14.0) as usize;
        let mut cube = |scene: &mut Scene, fi: &mut usize, p: [f32; 3], paint: usize, scale: f32| {
            if *fi < self.flame.len() && p[2] > 0.3 && scale > 0.08 {
                let o = &mut scene.objects[self.flame[*fi]];
                *fi += 1;
                o.paint = paint;
                o.pos = [p[0], p[1]];
                o.alt = p[2] * self.spacing;
                o.scale = scale;
            }
        };
        if lit > 0.0 {
            // the fire runs up the blade from the hilt: a white-hot edge, tongues licking up and back off it
            let along = [tip[0] - hand[0], tip[1] - hand[1], tip[2] - hand[2]];
            for q in 0..10 {
                let s = 0.18 + q as f32 / 9.0 * 1.12;
                if s > 0.18 + 1.2 * lit {
                    break;
                }
                let p = [hand[0] + along[0] * s, hand[1] + along[1] * s, hand[2] + along[2] * s];
                cube(scene, &mut fi, p, if q % 2 == 0 { 0 } else { 1 }, 1.1 * lit.max(0.5));
                for lick in 0..4 {
                    let up = (self.t * (3.0 + lick as f32) + hash(q * 3 + lick, 7.0)).fract();
                    let wob = [(hash(q * 3 + lick, tick as f32) - 0.5) * 3.0, (hash(q * 3 + lick, tick as f32 + 5.0) - 0.5) * 3.0];
                    cube(scene, &mut fi, [p[0] + wob[0] - 2.5 * up, p[1] + wob[1], p[2] + 1.5 + 13.0 * up], [1, 2, 2, 3][((up * 4.0) as usize).min(3)], (1.5 - 1.2 * up) * lit);
                }
            }
            let mid = [hand[0] + along[0] * 0.6, hand[1] + along[1] * 0.6];
            scene.lights.push(Light { pos: mid, radius: 58.0, colour: [1.0, 0.62, 0.28], strength: (0.9 + 0.25 * (self.t * 17.0).sin()) * lit });
            // embers shed off it
            for q in 0..10 {
                let up = (self.t * 1.6 + hash(q, 23.0)).fract();
                if n < self.bits.len() {
                    let o = &mut scene.objects[self.bits[n]];
                    o.paint = 1;
                    o.pos = [mid[0] - 10.0 * up + (hash(q, 25.0) - 0.5) * 8.0, mid[1] + (hash(q, 27.0) - 0.5) * 10.0];
                    o.alt = (hand[2] + along[2] * 0.6 + 16.0 * up) * self.spacing;
                    o.scale = (1.0 - up) * lit;
                    n += 1;
                }
            }
        }
        // the blow: a burning crescent hangs where the blade came down, and fire bursts where it lands
        let (swing, land) = (chop - 0.1, chop);
        let u = (t - swing) / 0.5;
        if (0.0..1.0).contains(&u) {
            let ff = people::RED_FPS;
            let (a, b) = (self.root(swing * ff, 1, pos), self.root(land * ff, 1, pos));
            let sh = self.root(land * ff, 0, pos);
            let pivot = [sh[0] - 7.0, sh[1], sh[2] + 6.0];
            let (va, vb) = ([a[0] - pivot[0], a[1] - pivot[1], a[2] - pivot[2]], [b[0] - pivot[0], b[1] - pivot[1], b[2] - pivot[2]]);
            let len = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            let (la, lb) = (len(va), len(vb));
            let head = ((t - swing) / 0.1).clamp(0.0, 1.0);
            for q in 0..26 {
                let s = 0.42 + 0.58 * q as f32 / 25.0;
                if q as f32 / 25.0 > head {
                    break;
                }
                // (the arc bulges up and forward between the two ends, as a swung blade's tip does)
                let v = [va[0] + (vb[0] - va[0]) * s + 9.0 * (s * 3.14).sin(), va[1] + (vb[1] - va[1]) * s, va[2] + (vb[2] - va[2]) * s + 5.0 * (s * 3.14).sin()];
                let l = len(v).max(0.01);
                let want = (la + (lb - la) * s).max(16.0) * 1.15;
                // older parts of the arc cool and thin; the outer edge is the hottest
                let age = (u - (s - 0.42) * 0.35) * 1.25;
                for (band, reach) in [1.0f32, 0.86, 0.72].iter().enumerate() {
                    let heat = 1.0 - age - band as f32 * 0.22 + (hash(q + band * 31, tick as f32) - 0.5) * 0.2;
                    if heat <= 0.0 {
                        continue;
                    }
                    let k = want * reach / l;
                    let paint = if heat > 0.8 { 0 } else if heat > 0.6 { 1 } else if heat > 0.4 { 2 } else if heat > 0.2 { 3 } else { 4 };
                    cube(scene, &mut fi, [pivot[0] + v[0] * k, pivot[1] + v[1] * k, pivot[2] + v[2] * k + 6.0 * age * age], paint, (0.7 + 0.9 * heat) * (1.2 - 0.25 * band as f32));
                }
            }
            let v = (t - land) / 0.4;
            if (0.0..1.0).contains(&v) {
                let g = [b[0] + 6.0, b[1]];
                scene.lights.push(Light { pos: g, radius: 85.0, colour: [1.0, 0.8, 0.5], strength: 2.2 * (1.0 - v) * (1.0 - v) });
                // a dome of fire swelling and breaking up, hottest at its heart
                let out = 1.0 - (1.0 - v) * (1.0 - v);
                for q in 0..70 {
                    let (a1, a2) = (hash(q, 51.0) * std::f32::consts::TAU, hash(q, 53.0) * 1.45);
                    let rr = (4.0 + 20.0 * out) * (0.35 + 0.65 * hash(q, 55.0));
                    let heat = 1.0 - v * 1.1 - rr / 40.0 + (hash(q, tick as f32) - 0.5) * 0.25;
                    if heat <= 0.0 {
                        continue;
                    }
                    let paint = if heat > 0.75 { 0 } else if heat > 0.55 { 1 } else if heat > 0.35 { 2 } else if heat > 0.15 { 3 } else { 4 };
                    cube(scene, &mut fi, [g[0] + rr * a2.cos() * a1.cos(), g[1] + rr * a2.cos() * a1.sin(), 1.0 + rr * a2.sin() * 0.9 + 8.0 * v], paint, 0.8 + 1.0 * heat);
                }
                // sparks flung low along the ground, and they fall
                for q in 0..22 {
                    let a = hash(q, 61.0) * std::f32::consts::TAU;
                    let d = (10.0 + 26.0 * hash(q, 63.0)) * out;
                    if n < self.bits.len() {
                        let o = &mut scene.objects[self.bits[n]];
                        o.paint = 1;
                        o.pos = [g[0] + d * a.cos(), g[1] + d * a.sin() * 0.8];
                        o.alt = (1.0 + (18.0 * hash(q, 65.0)) * (4.0 * v * (1.0 - v))).max(0.5) * self.spacing;
                        o.scale = 1.1 * (1.0 - v);
                        n += 1;
                    }
                }
            }
        }
        for &o in &self.flame[fi..] {
            scene.objects[o].pos = AWAY;
        }
        // HEROISM (light; Heph 2026-12-18: "should turn into an aura/glow around the whole figure"): a skin of
        // gold light close round her from the ground to above her head, streaming upward like flame and
        // drawing to a point over her, her own figure brightened inside it
        let on = ((t - a0) / 0.35).clamp(0.0, 1.0) * (1.0 - ((t - a1) / 0.4).clamp(0.0, 1.0)) * self.only.map_or(1.0, |k| (k == 2) as u8 as f32);
        scene.objects[self.floor].pos = AWAY;
        scene.objects[self.obj].flash = 0.22 * on * (0.8 + 0.2 * (self.t * 9.0).sin());
        let mut ai = 0;
        if on > 0.0 {
            let top = 50.0 + 14.0 * on;
            for q in 0..self.aura.len() {
                let up = (self.t * (0.7 + 0.5 * hash(q, 81.0)) + hash(q, 83.0)).fract();
                let z = up * top;
                // her outline: wide at the feet and skirt, in at the waist, round the head, then a flame's tip
                let body = if z < 40.0 { 11.5 - 2.5 * (z / 40.0 * 3.14).sin() } else { 11.5 * (1.0 - (z - 40.0) / (top - 40.0)).max(0.0).powf(0.7) };
                let a = q as f32 * 2.399_963 + 0.5 * (self.t * 2.0 + q as f32).sin();
                let r = body * (1.0 + 0.14 * (self.t * 7.0 + q as f32 * 1.7).sin()) * (0.6 + 0.4 * on);
                // (thinner on the side toward the camera, so she is seen through it)
                if a.sin() > 0.3 && q % 2 == 0 {
                    continue;
                }
                let o = &mut scene.objects[self.aura[ai]];
                ai += 1;
                o.paint = if hash(q, 85.0) < 0.12 + 0.2 * up { 0 } else if up > 0.55 { 1 } else { 10 };
                o.pos = [pos[0] + r * a.cos(), pos[1] + r * a.sin() * 0.85];
                o.alt = (z + 0.5) * self.spacing;
                o.scale = (1.1 - 0.6 * up) * (0.5 + 0.5 * on);
            }
            scene.lights.push(Light { pos, radius: 70.0, colour: [1.0, 0.88, 0.55], strength: (0.9 + 0.15 * (self.t * 9.0).sin()) * on });
            // sparks let go from its tip
            for q in 0..14 {
                let up = (self.t * 0.9 + hash(q, 17.0)).fract();
                if n < self.bits.len() {
                    let o = &mut scene.objects[self.bits[n]];
                    o.paint = 4;
                    o.pos = [pos[0] + (hash(q, 19.0) - 0.5) * 14.0 * (1.0 - up), pos[1] + (hash(q, 21.0) - 0.5) * 10.0 * (1.0 - up)];
                    o.alt = (40.0 + up * 34.0) * self.spacing;
                    o.scale = (1.1 - up) * on;
                    n += 1;
                }
            }
        }
        for &o in &self.aura[ai..] {
            scene.objects[o].pos = AWAY;
        }
    }
}

/// The Monk's magic (Heph 2026-12-18: "Flying Leap (air), Burning Fist (fire), Death Strike (death). They dont
/// need 'circles', just particle and lighting effects"; air is the wind element). One pass of her kata is all
/// three, each on the move that suits it:
/// FLYING LEAP: her floating double-spin kick becomes a long leap on the wind: dust flung out where she takes
/// off, ribbons of wind winding round her as she turns, leaves caught up in it, a ring where she comes down.
/// BURNING FIST: her hand catches fire as she falls, trails flame into the palm strike, and the blow bursts.
/// DEATH STRIKE: through the slow bend backwards shadow is drawn in to her foot; the snap kick cuts a black
/// crescent, one white flash, and a ring of shadow and ash goes out from it.
/// She leaps one way on one pass and back again on the next.
struct MonkCast {
    at: [f32; 2],
    obj: usize,
    strands: Vec<Strand>,
    roots: Vec<[[f32; 3]; 4]>,
    /// Right and left hands and feet in each frame of the kata.
    points: Vec<[[f32; 3]; 4]>,
    bits: Vec<usize>,
    heat: Vec<usize>,
    smoke: Vec<usize>,
    petals: Vec<usize>,
    /// Where her right hand and right foot have just been (world px, slices), newest first.
    trail: [std::collections::VecDeque<[f32; 3]>; 2],
    /// What she does to the plants this frame: (where, radius, strength).
    forces: Vec<([f32; 2], f32, f32)>,
    t: f32,
    spacing: f32,
    /// Played one move at a time: only this one's magic shows (0 Flying Leap, 1 Burning Fist, 2 Death Strike).
    only: Option<usize>,
}

impl MonkCast {
    const LEAP: f32 = 40.0;
    fn parts(assets: &Assets, objects: &mut Vec<susuki::scene::Object>, at: [f32; 2]) -> Result<MonkCast, String> {
        use susuki::scene::{Motion, Object};
        let mut put = |id: &str| -> Result<usize, String> {
            let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
            objects.push(Object { tall: 1.0, def, paint: 0, pos: AWAY, turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
            Ok(objects.len() - 1)
        };
        let obj = put("person-monk-kata")?;
        let mut strands = Vec::new();
        for s in 0..4 {
            let braid = s < 2;
            let sizes: &[f32] = if braid { &people::BRAID } else { &people::SASH };
            let mut links = Vec::new();
            for k in 0..sizes.len() {
                links.push(put(&format!("person-monk-{}-{k}", if braid { "braid" } else { "sash" }))?);
            }
            strands.push(Strand::new(links, sizes, people::LINK_GAP, if braid { 4.6 } else { 4.2 }, if braid { 24.0 } else { 13.0 }));
        }
        let bits = (0..140).map(|_| put("fx-ember")).collect::<Result<Vec<_>, _>>()?;
        let heat = (0..420).map(|_| put("fx-heat")).collect::<Result<Vec<_>, _>>()?;
        let smoke = (0..160).map(|_| put("fx-smoke")).collect::<Result<Vec<_>, _>>()?;
        let petals = (0..40).map(|_| put("fx-petal")).collect::<Result<Vec<_>, _>>()?;
        let roots = (0..people::KATA_FRAMES).map(|k| people::monk_roots(&people::monk_kata(k))).collect();
        let points = (0..people::KATA_FRAMES).map(|k| people::monk_points(&people::monk_kata(k))).collect();
        Ok(MonkCast { at, obj, strands, roots, points, bits, heat, smoke, petals, trail: Default::default(), forces: Vec::new(), t: 0.0, spacing: app::tilted(40.0).1, only: None })
    }
    /// Seconds of one pass, when in it she is, and which way she is going (1 out, -1 back).
    fn when(&self) -> (f32, f32, f32) {
        let span = people::KATA_FRAMES as f32 / people::KATA_FPS;
        (span, self.t % span, if (self.t / span) as usize % 2 == 0 { 1.0 } else { -1.0 })
    }
    /// How far through the leap she is, 0..1.
    fn leap(t: f32) -> f32 {
        ((t * 10.0 - 10.0) / 12.5).clamp(0.0, 1.0)
    }
    /// Where she is now, and how high off the ground (slices).
    fn pos(&self) -> ([f32; 2], f32) {
        let (_, t, dir) = self.when();
        let l = Self::leap(t);
        let from = if dir > 0.0 { 0.0 } else { Self::LEAP };
        let (_, lift) = people::kata_motion(t);
        // (a Flying Leap goes twice as high as the kata's kick, and carries her across the ground)
        let high = if l > 0.0 && l < 1.0 { lift * 2.2 } else { lift };
        ([self.at[0] + from + dir * Self::LEAP * l * l * (3.0 - 2.0 * l), self.at[1]], high)
    }
    fn step(&mut self, scene: &mut Scene, dt: f32) {
        use susuki::scene::Light;
        self.t += dt;
        let (_, t, dir) = self.when();
        let (pos, lift) = self.pos();
        let (spin, _) = people::kata_motion(t);
        // she faces the way she is going
        let turn = -dir * std::f32::consts::FRAC_PI_2 + spin;
        let o = &mut scene.objects[self.obj];
        o.pos = pos;
        o.turn = turn;
        o.alt = lift * self.spacing;
        let f = t * people::KATA_FPS;
        let (k, u) = (f.floor() as usize % self.roots.len(), f.fract());
        let next = (k + 1) % self.roots.len();
        let (sn, cs) = turn.sin_cos();
        let world = |a: [f32; 3], b: [f32; 3]| {
            let r = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u];
            [pos[0] + r[0] * cs - r[1] * sn, pos[1] + r[0] * sn + r[1] * cs, r[2] + lift]
        };
        let l = Self::leap(t);
        let airborne = l > 0.0 && l < 1.0;
        for (s, strand) in self.strands.iter_mut().enumerate() {
            let root = world(self.roots[k][s], self.roots[next][s]);
            // the wind she rides streams her braids and sashes out behind her
            strand.force = if airborne { [-dir * 900.0, 0.0, 300.0] } else { [0.0; 3] };
            strand.step(scene, root, pos, turn, self.spacing, dt);
        }
        let hand = world(self.points[k][0], self.points[next][0]);
        let foot = world(self.points[k][2], self.points[next][2]);
        for (tr, p) in self.trail.iter_mut().zip([hand, foot]) {
            tr.push_front(p);
            tr.truncate(16);
        }
        let hash = |n: usize, k: f32| ((n as f32 * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs();
        let tick = (self.t * 14.0) as usize as f32;
        let sp = self.spacing;
        let (mut bi, mut hi, mut si, mut pi) = (0, 0, 0, 0);
        let pools = (self.bits.clone(), self.heat.clone(), self.smoke.clone(), self.petals.clone());
        let mut put = |scene: &mut Scene, pool: &Vec<usize>, k: &mut usize, p: [f32; 3], paint: usize, scale: f32| {
            if *k < pool.len() && scale > 0.06 && p[2] > 0.2 {
                let o = &mut scene.objects[pool[*k]];
                *k += 1;
                o.paint = paint;
                o.pos = [p[0], p[1]];
                o.alt = p[2] * sp;
                o.scale = scale;
            }
        };
        self.forces.clear();
        let tau = std::f32::consts::TAU;
        let (t_off, t_land) = (1.0, 2.25);
        let from = if dir > 0.0 { 0.0 } else { Self::LEAP };
        let (start, end) = ([self.at[0] + from, self.at[1]], [self.at[0] + from + dir * Self::LEAP, self.at[1]]);

        // FLYING LEAP (wind)
        // dust and torn grass flung out in a ring where she leaves the ground and where she comes down
        for (j, &(when, c, size)) in [(t_off, start, 1.0f32), (t_land, end, 1.25)].iter().enumerate() {
            let v = (t - when) / 0.6;
            if (0.0..1.0).contains(&v) {
                let out = 1.0 - (1.0 - v) * (1.0 - v);
                for q in 0..22 {
                    let a = q as f32 / 22.0 * tau + hash(q, j as f32);
                    let d = (5.0 + 24.0 * out) * size * (0.7 + 0.4 * hash(q, 3.0));
                    put(scene, &pools.0, &mut bi, [c[0] + d * a.cos(), c[1] + d * a.sin() * 0.85, 1.0 + 7.0 * v * hash(q, 5.0)], 2, (1.0 + 1.3 * v) * (1.0 - v * v));
                    if q % 3 == 0 {
                        put(scene, &pools.2, &mut si, [c[0] + d * 0.8 * a.cos(), c[1] + d * 0.8 * a.sin() * 0.85, 1.5 + 5.0 * v], 1, (0.5 + 0.5 * v) * (1.0 - v));
                    }
                }
                self.forces.push((c, 20.0 + 34.0 * out * size, -1.0 * (1.0 - v)));
            }
        }
        if airborne && self.only.map_or(true, |k| k == 0) {
            // ribbons of wind winding up round her, turning as she turns, and the air under her drawn up after
            let wide = (l * 3.14).sin().max(0.0);
            for rib in 0..4 {
                for j in 0..22 {
                    let back = j as f32 / 21.0;
                    let a = spin * 0.8 + self.t * 5.0 + rib as f32 * tau / 4.0 - back * 3.0;
                    let r = 9.0 + 9.0 * back;
                    let z = lift + 22.0 - 30.0 * back + 3.0 * (self.t * 6.0 + rib as f32).sin();
                    put(scene, &pools.1, &mut hi, [pos[0] + r * a.cos() - dir * 8.0 * back, pos[1] + r * a.sin() * 0.85, z], if j < 8 { 8 } else { 16 }, (1.5 - 1.1 * back) * (0.4 + 0.6 * wide));
                }
            }
            for q in 0..16 {
                let up = (self.t * 2.2 + hash(q, 91.0)).fract();
                let a = q as f32 * 2.4 + self.t * 4.0;
                let r = 12.0 * (1.0 - 0.6 * up);
                put(scene, &pools.1, &mut hi, [pos[0] + r * a.cos(), pos[1] + r * a.sin() * 0.85, up * lift.max(4.0)], 16, 0.45 * (1.0 - up) * wide);
            }
            // streaks torn off behind her along her way
            for q in 0..7 {
                let z = lift + 4.0 + 5.0 * q as f32;
                let len = 14.0 + 16.0 * hash(q, 101.0);
                let slide = (self.t * 3.0 + hash(q, 103.0)).fract();
                for j in 0..8 {
                    let back = j as f32 / 7.0;
                    put(scene, &pools.1, &mut hi, [pos[0] - dir * (8.0 + len * (back + slide)), pos[1] + (hash(q, 105.0) - 0.5) * 16.0, z], 8, (0.9 - 0.7 * back) * (1.0 - slide) * wide);
                }
            }
            // leaves and petals caught up in it
            for q in 0..18 {
                let a = q as f32 * 2.399 + self.t * (4.0 + hash(q, 93.0) * 2.0);
                let r = 14.0 + 12.0 * hash(q, 95.0);
                let z = lift * (0.2 + 0.9 * hash(q, 97.0)) + 6.0 * (self.t * 3.0 + q as f32).sin() + 6.0;
                put(scene, &pools.3, &mut pi, [pos[0] + r * a.cos() - dir * 10.0, pos[1] + r * a.sin() * 0.85, z], if q % 3 == 0 { 0 } else { 4 }, 1.0 * wide);
            }
            scene.lights.push(Light { pos, radius: 60.0, colour: [0.8, 0.95, 1.0], strength: 0.45 * wide });
            self.forces.push((pos, 30.0, -0.8 * wide));
        }

        // BURNING FIST (fire): alight from the top of the leap, into the palm strike, guttering after
        let (t_hit, t_out) = (2.3, 3.0);
        let lit = ((t - 1.75) / 0.3).clamp(0.0, 1.0) * (1.0 - ((t - t_out) / 0.3).clamp(0.0, 1.0)) * self.only.map_or(1.0, |k| (k == 1) as u8 as f32);
        if lit > 0.0 {
            // the hand wrapped in fire, tongues licking up off it
            for q in 0..14 {
                let up = (self.t * (2.5 + hash(q, 7.0) * 2.0) + hash(q, 9.0)).fract();
                let w = [(hash(q, tick) - 0.5) * 5.0, (hash(q, tick + 5.0) - 0.5) * 5.0];
                put(scene, &pools.1, &mut hi, [hand[0] + w[0] * (1.0 - up), hand[1] + w[1] * (1.0 - up), hand[2] + 11.0 * up], [0, 1, 2, 3][((up * 4.0) as usize).min(3)], (1.5 - 1.2 * up) * lit);
            }
            // and the flame it drags behind it through the air
            for (j, p) in self.trail[0].iter().enumerate().skip(1) {
                let age = j as f32 / 16.0;
                for q in 0..2 {
                    let w = [(hash(j * 2 + q, tick) - 0.5) * 4.0, (hash(j * 2 + q, tick + 3.0) - 0.5) * 4.0];
                    put(scene, &pools.1, &mut hi, [p[0] + w[0], p[1] + w[1], p[2] + 5.0 * age], if age < 0.2 { 1 } else if age < 0.5 { 2 } else if age < 0.8 { 3 } else { 4 }, (1.3 - age) * lit);
                }
            }
            scene.lights.push(Light { pos: [hand[0], hand[1]], radius: 55.0, colour: [1.0, 0.6, 0.26], strength: (1.0 + 0.25 * (self.t * 17.0).sin()) * lit });
        }
        let v = (t - t_hit) / 0.45;
        if (0.0..1.0).contains(&v) {
            // the blow: a short fan of fire off the palm (it goes no further than a step), sparks, a hard light
            let out = 1.0 - (1.0 - v) * (1.0 - v);
            let c = [end[0] + dir * 13.0, end[1], hand[2].max(6.0)];
            for q in 0..80 {
                let (a, e) = ((hash(q, 51.0) - 0.5) * 2.2, (hash(q, 53.0) - 0.4) * 1.6);
                let rr = (3.0 + 22.0 * out) * (0.3 + 0.7 * hash(q, 55.0));
                let heat = 1.0 - v * 1.1 - rr / 44.0 + (hash(q, tick) - 0.5) * 0.25;
                if heat > 0.0 {
                    let paint = if heat > 0.75 { 0 } else if heat > 0.55 { 1 } else if heat > 0.35 { 2 } else if heat > 0.15 { 3 } else { 4 };
                    put(scene, &pools.1, &mut hi, [c[0] + dir * rr * a.cos() * e.cos(), c[1] + rr * a.sin() * e.cos(), c[2] + rr * e.sin() + 7.0 * v], paint, 0.8 + 1.0 * heat);
                }
            }
            for q in 0..24 {
                let a = (hash(q, 61.0) - 0.5) * 2.6;
                let d = (8.0 + 30.0 * hash(q, 63.0)) * out;
                put(scene, &pools.0, &mut bi, [c[0] + dir * d * a.cos(), c[1] + d * a.sin(), (c[2] + 14.0 * hash(q, 65.0) * (4.0 * v * (1.0 - v)) - 8.0 * v).max(0.5)], 1, 1.1 * (1.0 - v));
            }
            for q in 0..10 {
                put(scene, &pools.2, &mut si, [c[0] + dir * (6.0 + 12.0 * hash(q, 67.0)), c[1] + (hash(q, 69.0) - 0.5) * 16.0, c[2] + 6.0 + 22.0 * v * hash(q, 71.0)], 0, (0.6 + 1.2 * v) * (v * 3.0).min(1.0) * (1.0 - v));
            }
            scene.lights.push(Light { pos: [c[0], c[1]], radius: 90.0, colour: [1.0, 0.8, 0.5], strength: 2.4 * (1.0 - v) * (1.0 - v) });
            self.forces.push(([c[0] + dir * 10.0, c[1]], 18.0 + 26.0 * out, -1.0 * (1.0 - v)));
        }

        // DEATH STRIKE (death): shadow gathers to her foot through the bend, the kick lets it go
        let (t_draw, t_kick) = (3.0, 4.1);
        let gather = ((t - t_draw) / 0.9).clamp(0.0, 1.0) * (1.0 - ((t - t_kick - 0.1) / 0.15).clamp(0.0, 1.0)) * self.only.map_or(1.0, |k| (k == 2) as u8 as f32);
        if gather > 0.0 {
            // wisps of shadow drawn in along the ground from all round, winding as they come, up into the foot
            for q in 0..44 {
                let inn = (self.t * (0.7 + 0.4 * hash(q, 31.0)) + hash(q, 33.0)).fract();
                let a = q as f32 * 2.399 + inn * 2.2;
                let r = 44.0 * (1.0 - inn) * (1.0 - inn) + 2.0;
                let z = 1.0 + (foot[2] - 1.0) * inn * inn * inn;
                let p = [foot[0] + r * a.cos(), foot[1] + r * a.sin() * 0.85, z];
                put(scene, &pools.2, &mut si, p, 2, (0.5 + 0.9 * inn) * gather);
                if q % 4 == 0 {
                    put(scene, &pools.1, &mut hi, [p[0], p[1], p[2] + 1.5], if inn > 0.7 { 11 } else { 12 }, 0.5 * gather);
                }
            }
            // the foot itself goes dark, a violet rim to it
            for q in 0..8 {
                let a = q as f32 / 8.0 * tau + self.t * 5.0;
                put(scene, &pools.2, &mut si, [foot[0] + 3.0 * a.cos(), foot[1] + 3.0 * a.sin(), foot[2] + (hash(q, tick) - 0.5) * 3.0], 2, 1.2 * gather);
            }
            self.forces.push((pos, 40.0, 0.0));
        }
        let v = (t - t_kick) / 0.7;
        if (0.0..1.0).contains(&v) {
            // the kick's path is cut out of the air in black, edged violet
            for (j, p) in self.trail[1].iter().enumerate() {
                let age = j as f32 / 16.0 + v * 0.6;
                if age < 1.0 {
                    put(scene, &pools.2, &mut si, *p, 2, 2.3 * (1.0 - age));
                    put(scene, &pools.2, &mut si, [p[0], p[1], p[2] - 3.0], 2, 1.8 * (1.0 - age));
                    put(scene, &pools.1, &mut hi, [p[0], p[1], p[2] + 2.5], if j < 3 { 11 } else { 12 }, 0.9 * (1.0 - age));
                }
            }
            // one white flash at the top of it, then a ring of shadow goes out low and ash drifts down
            let c = [pos[0] + dir * 10.0, pos[1], 20.0];
            if v < 0.12 {
                scene.lights.push(Light { pos: [c[0], c[1]], radius: 110.0, colour: [0.9, 0.86, 1.0], strength: 3.0 * (1.0 - v / 0.12) });
                for q in 0..14 {
                    let a = q as f32 / 14.0 * tau;
                    put(scene, &pools.1, &mut hi, [c[0] + 5.0 * a.cos(), c[1], c[2] + 5.0 * a.sin()], 8, 1.4);
                }
            }
            let out = 1.0 - (1.0 - v) * (1.0 - v);
            for q in 0..56 {
                let a = q as f32 / 56.0 * tau + hash(q, 41.0) * 0.2;
                let d = (6.0 + 46.0 * out) * (0.85 + 0.3 * hash(q, 43.0));
                let p = [c[0] + d * a.cos(), c[1] + d * a.sin() * 0.85, 1.5 + 5.0 * hash(q, 45.0) * (1.0 - v)];
                put(scene, &pools.2, &mut si, p, 2, (0.9 + 1.2 * out) * (1.0 - v));
                if q % 3 == 0 {
                    put(scene, &pools.1, &mut hi, [p[0], p[1], p[2] + 2.0], 12, 0.7 * (1.0 - v));
                }
            }
            for q in 0..22 {
                let fall = (v * 1.3 - hash(q, 47.0) * 0.3).clamp(0.0, 1.0);
                let a = hash(q, 49.0) * tau;
                let d = 6.0 + 22.0 * hash(q, 57.0);
                put(scene, &pools.3, &mut pi, [c[0] + d * a.cos() + 3.0 * (self.t * 3.0 + q as f32).sin(), c[1] + d * a.sin() * 0.85, 30.0 * (1.0 - fall) + 1.0], 3, 1.0 - fall * 0.7);
            }
            scene.lights.push(Light { pos: [c[0], c[1]], radius: 70.0, colour: [0.5, 0.3, 0.9], strength: 0.9 * (1.0 - v) });
            self.forces.push(([c[0], c[1]], 16.0 + 44.0 * out, -0.9 * (1.0 - v)));
        }
        for (pool, used) in [(&pools.0, bi), (&pools.1, hi), (&pools.2, si), (&pools.3, pi)] {
            for &o in &pool[used..] {
                scene.objects[o].pos = AWAY;
            }
        }
    }
}

/// The Smith's hammer swing, from four sides at once (SWING_ID picks another object).
fn swing_show(assets: &Assets) -> Result<Setup, String> {
    use susuki::scene::{Light, Motion, Object};
    let id = susuki::app::var("SWING_ID").unwrap_or_else(|_| "person-smith-mid-swing".into());
    let def = assets.def(&id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
    let mut objects = Vec::new();
    for (k, turn) in [0.0f32, 0.785, 1.571, 3.142].iter().enumerate() {
        objects.push(Object { tall: 1.0, def, paint: 0, pos: [34.0 + k as f32 * 48.0, 70.0], turn: *turn, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
    }
    let mut scene = Scene::new(objects, [212.0, 110.0], None, susuki::effects::Effects::new(&assets.sprites));
    scene.day = Some(0.45);
    scene.lights.push(Light { pos: [106.0, 60.0], radius: 80.0, colour: [1.0, 0.75, 0.5], strength: 0.5 });
    scene.focus = [106.0, 50.0];
    Ok(Setup { scale: 4.0, tilt: 40.0, ..Setup::new(scene) })
}

/// The size ladder (Heph 2026-12-18): tiny 16, small 32, medium 48, large 64, huge 96, giant 128 px tall, stood in
/// a row. Stand-ins: the Smith's builds, scaled where no build of that size exists yet (tiny = the chibi at half
/// size; huge and giant = the tall build enlarged).
fn size_ladder(assets: &Assets) -> Result<Setup, String> {
    use susuki::scene::{Motion, Object};
    let mut objects = Vec::new();
    let mut x: f32 = 24.0;
    for (id, px, native) in [("person-smith-ready", 16.0, 34.0), ("person-smith-ready", 32.0, 34.0), ("person-smith-mid-ready", 48.0, 48.0), ("person-smith-tall-ready", 64.0, 64.0), ("person-smith-tall-ready", 96.0, 64.0), ("person-smith-tall-ready", 128.0, 64.0)] {
        let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        let scale: f32 = if f32::abs(px - native) < 3.0 { 1.0 } else { px / native };
        x += px * 0.28;
        objects.push(Object { tall: 1.0, def, paint: 0, pos: [x, 150.0], turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale });
        x += px * 0.28 + 14.0;
    }
    let def = assets.def("swordsman-idle").ok_or("no swordsman")?;
    objects.push(Object { tall: 1.0, def, paint: 0, pos: [10.0, 150.0], turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
    let mut scene = Scene::new(objects, [x + 20.0, 200.0], None, susuki::effects::Effects::new(&assets.sprites));
    scene.day = Some(0.45);
    scene.focus = [(x + 20.0) * 0.5, 90.0];
    Ok(Setup { scale: 3.0, tilt: 40.0, ..Setup::new(scene) })
}

/// Bearings (Heph 2026-12-18: "heart"): the same Smith walking two rings, one with sass (a slow hip-rolling strut),
/// one timid (quick tiptoe steps, hammer hugged, eyes shut); each with her tail hung as a spring chain.
fn bearings(assets: &Assets) -> Result<Setup, String> {
    use susuki::scene::{Light, Motion, Object};
    let mut objects = Vec::new();
    let mut put = |id: &str, pos: [f32; 2], turn: f32| -> Result<usize, String> {
        let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        objects.push(Object { tall: 1.0, def, paint: 0, pos, turn, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
        Ok(objects.len() - 1)
    };
    let mut walkers = Vec::new();
    let both = susuki::app::var("BEARING_SIZES").is_ok();
    let list: Vec<(&str, [f32; 2], f32, f32, f32, people::Bearing, people::Build)> = if both {
        // BEARING_SIZES: the chibi and the tall build side by side, each with both bearings
        vec![
            ("person-smith-sassy", [45.0, 70.0], 10.0, 8.0, 1.0, people::SASSY, people::CHIBI),
            ("person-smith-mid-sassy", [145.0, 70.0], 13.5, 8.0, 1.0, people::SASSY, people::MID),
            ("person-smith-tall-sassy", [245.0, 70.0], 17.0, 8.0, 1.0, people::SASSY, people::TALL),
        ]
    } else {
        vec![("person-smith-sassy", [62.0, 64.0], 10.0, 8.0, 1.0, people::SASSY, people::CHIBI), ("person-smith-timid", [148.0, 64.0], 20.0, 14.0, -1.0, people::TIMID, people::CHIBI)]
    };
    for (id, centre, speed, fps, dir, bearing, build) in list {
        // the tail's root in each frame of the gait
        let (w, c) = if build.z > 1.5 { (52, 68) } else if build.z > 1.0 { (42, 52) } else { (30, 36) };
        let roots: Vec<[f32; 3]> = (0..8)
            .map(|k| {
                let pose = people::gait(k, &bearing);
                let drop = people::grounded(&people::smith_as(&pose, &build), w, w, c).1;
                let r = people::tail_root_as(&pose, &build);
                [r[0], r[1], r[2] - drop]
            })
            .collect();
        let obj = put(id, centre, 0.0)?;
        let mut locks = Vec::new();
        for k in 0..people::LOCKS.len() {
            locks.push(put(&format!("person-lock-{k}"), centre, 0.0)?);
        }
        walkers.push(Walker { obj, centre, speed, fps, dir, roots, chain: Chain::new(locks, people::LOCK_GAP) });
    }
    if both {
        // each size in its ready stance, in the middle of its ring
        for (id, x) in [("person-smith-ready", 45.0), ("person-smith-mid-ready", 145.0), ("person-smith-tall-ready", 245.0)] {
            put(id, [x, 70.0], 0.0)?;
        }
    }
    for (k, id) in ["grown-tuft", "grown-daisy", "grown-tuft", "grown-fern", "grown-tuft"].iter().enumerate() {
        let _ = put(id, [22.0 + k as f32 * 42.0, 112.0 - (k % 2) as f32 * 6.0], k as f32);
    }
    let wide = if both { 290.0 } else { 210.0 };
    let mut scene = Scene::new(objects, [wide, 130.0], None, susuki::effects::Effects::new(&assets.sprites));
    scene.day = Some(susuki::app::var("DAY").ok().and_then(|v| v.parse().ok()).unwrap_or(0.45));
    scene.lights.push(Light { pos: [wide * 0.5, 40.0], radius: 50.0, colour: [1.0, 0.7, 0.4], strength: 0.6 });
    scene.focus = [wide * 0.5, 52.0];
    let spacing = app::tilted(40.0).1;
    Ok(Setup { play: Some(Box::new(Rings { walkers, t: 0.0, spacing, focus: [wide * 0.5, 52.0] })), scale: 4.0, tilt: 40.0, ..Setup::new(scene) })
}

struct Walker {
    obj: usize,
    centre: [f32; 2],
    speed: f32,
    fps: f32,
    dir: f32,
    roots: Vec<[f32; 3]>,
    chain: Chain,
}

struct Rings {
    walkers: Vec<Walker>,
    t: f32,
    spacing: f32,
    focus: [f32; 2],
}

const BEARING_R: f32 = 30.0;

impl Play for Rings {
    fn update(&mut self, scene: &mut Scene, assets: &Assets, _keys: &Keys, cam_angle: f32, dt: f32) {
        self.auto(scene, assets, cam_angle, dt);
    }
    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, _cam_angle: f32, dt: f32) {
        self.t += dt;
        for w in &mut self.walkers {
            let a = w.dir * self.t * w.speed / BEARING_R;
            let o = &mut scene.objects[w.obj];
            o.pos = [w.centre[0] + BEARING_R * a.sin(), w.centre[1] + BEARING_R * a.cos()];
            let dir = [w.dir * a.cos(), -w.dir * a.sin()];
            let step = std::f32::consts::FRAC_PI_4;
            o.turn = (susuki::scene::facing(dir) / step).round() * step;
            let (pos, turn) = (o.pos, o.turn);
            let r = w.roots[((self.t * w.fps).floor() as usize) % 8];
            let (sn, cs) = turn.sin_cos();
            let root = [pos[0] + r[0] * cs - r[1] * sn, pos[1] + r[0] * sn + r[1] * cs, r[2]];
            w.chain.step(scene, root, [sn, -cs], turn, self.spacing, dt);
        }
    }
    fn done(&self) -> bool {
        self.walkers.iter().all(|w| self.t * w.speed > std::f32::consts::TAU * BEARING_R)
    }
    fn report(&self, _cut: bool) -> bool {
        println!("both bearings walked their rings in {:.1} s", self.t);
        true
    }
    fn focus(&self) -> [f32; 2] {
        self.focus
    }
}

struct RingWalk {
    walker: usize,
    centre: [f32; 2],
    t: f32,
    chain: Chain,
    spacing: f32,
}

/// A spring chain (hair, a scarf, a charm's cord): points in the world (x, y in px, z in slices), the first held
/// at its root, the rest falling, lagging and swinging, each kept its gap from the one before (Verlet).
struct Chain {
    objects: Vec<usize>,
    now: Vec<[f32; 3]>,
    was: Vec<[f32; 3]>,
    gap: f32,
}

/// Slices a second squared the locks fall at, and how much of their speed they keep each step.
const CHAIN_FALL: f32 = 260.0;
const CHAIN_KEEP: f32 = 0.92;

impl Chain {
    fn new(objects: Vec<usize>, gap: f32) -> Chain {
        let n = objects.len() + 1;
        Chain { objects, now: vec![[0.0; 3]; n], was: vec![[0.0; 3]; n], gap }
    }
    /// Moves the chain on by `dt` with its root at `root`, `back` the way behind the body (unit, in the world); the
    /// locks are drawn between the points.
    fn step(&mut self, scene: &mut Scene, root: [f32; 3], back: [f32; 2], turn: f32, spacing: f32, dt: f32) {
        if self.now[0] == [0.0; 3] {
            // first step: hang straight down behind the root
            for (k, p) in self.now.iter_mut().enumerate() {
                *p = [root[0] + back[0] * k as f32 * 1.2, root[1] + back[1] * k as f32 * 1.2, root[2] - k as f32 * self.gap];
            }
            self.was = self.now.clone();
        }
        self.now[0] = root;
        self.was[0] = root;
        for k in 1..self.now.len() {
            let (p, q) = (self.now[k], self.was[k]);
            // a light pull back from the body, so the tail hangs off the back of the head rather than through it
            let push = [back[0] * 30.0, back[1] * 30.0];
            self.was[k] = p;
            self.now[k] = [
                p[0] + (p[0] - q[0]) * CHAIN_KEEP + push[0] * dt * dt,
                p[1] + (p[1] - q[1]) * CHAIN_KEEP + push[1] * dt * dt,
                p[2] + (p[2] - q[2]) * CHAIN_KEEP - CHAIN_FALL * dt * dt,
            ];
        }
        for _ in 0..4 {
            for k in 1..self.now.len() {
                let (a, b) = (self.now[k - 1], self.now[k]);
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-4);
                let f = self.gap / l;
                self.now[k] = [a[0] + d[0] * f, a[1] + d[1] * f, a[2] + d[2] * f];
            }
        }
        for (k, &o) in self.objects.iter().enumerate() {
            let (a, b) = (self.now[k], self.now[k + 1]);
            let m = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5];
            let half = ((2.0 * people::LOCKS[k]).ceil() + 2.0) * 0.5;
            let obj = &mut scene.objects[o];
            obj.pos = [m[0], m[1]];
            obj.alt = (m[2] - half).max(0.0) * spacing;
            obj.turn = turn;
        }
    }
}

/// px a second: about what her stride covers at ten frames a second.
const RING_SPEED: f32 = 15.0;
const RING_R: f32 = 30.0;

impl Play for RingWalk {
    fn update(&mut self, scene: &mut Scene, assets: &Assets, _keys: &Keys, cam_angle: f32, dt: f32) {
        self.auto(scene, assets, cam_angle, dt);
    }
    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, _cam_angle: f32, dt: f32) {
        self.t += dt;
        let a = self.t * RING_SPEED / RING_R;
        let o = &mut scene.objects[self.walker];
        o.pos = [self.centre[0] + RING_R * a.sin(), self.centre[1] + RING_R * a.cos()];
        let dir = [a.cos(), -a.sin()];
        let turn = susuki::scene::facing(dir);
        let step = std::f32::consts::FRAC_PI_4;
        o.turn = if susuki::app::var("WALK_FREE").is_ok() { turn } else { (turn / step).round() * step };
        // the tail's root, carried round with the body (and bobbing with the walk: down as the feet are apart)
        let (pos, turn) = (o.pos, o.turn);
        let frame = ((self.t * 10.0).floor() as usize) % 8;
        let bob = 0.7 * (frame as f32 / 8.0 * std::f32::consts::TAU).cos().abs() - 0.7;
        let r = people::tail_root();
        let (sn, cs) = turn.sin_cos();
        let root = [pos[0] + r[0] * cs - r[1] * sn, pos[1] + r[0] * sn + r[1] * cs, r[2] + bob];
        let back = [sn, -cs];
        self.chain.step(scene, root, back, turn, self.spacing, dt);
    }
    fn done(&self) -> bool {
        self.t * RING_SPEED > std::f32::consts::TAU * RING_R
    }
    fn report(&self, _cut: bool) -> bool {
        println!("walked a ring of {RING_R} px in {:.1} s", self.t);
        true
    }
    fn focus(&self) -> [f32; 2] {
        [110.0, 62.0]
    }
}

/// Insects (insects.rs) over seed 7's meadow by a lake: a walker strolls through the flowers and along the water,
/// and the bugs scatter (or, bees by their flowers, swarm) and drift back. DAY sets the hour; after about 0.72 the
/// fireflies come out. BUGS_AT=x,y puts the stroll somewhere else.
fn bug_meadow(assets: &Assets, args: &Args) -> Result<Setup, String> {
    use susuki::scene::{Motion, Object};
    let mut setup = shard_view(assets, args)?;
    let land: &'static land::Land = Box::leak(Box::new(land::Land::load(&susuki::app::var("SHARD").unwrap_or_else(|_| "out/shard-7.bin".into()))?));
    let spacing = app::tilted(setup.tilt).1;
    let scene = &mut setup.scene;
    let world = scene.world;
    let flower_defs: Vec<usize> = ["grown-daisy", "grown-lupine", "grown-sunflower"].iter().filter_map(|id| assets.def(id)).collect();
    let flowers: Vec<[f32; 2]> = scene.objects.iter().filter(|o| flower_defs.contains(&o.def)).map(|o| o.pos).collect();
    let mut water = Vec::new();
    let mut y = 2.0;
    while y < world[1] {
        let mut x = 2.0;
        while x < world[0] {
            if land.water(x, y).is_some() || land.top(x, y) > 0.0 && land.stream(x, y) {
                water.push([x, y]);
            }
            x += 4.0;
        }
        y += 4.0;
    }
    // the stroll's middle: where flowers and water are both close, unless told
    let centre = susuki::app::var("BUGS_AT").ok().and_then(|v| {
        let p: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        (p.len() == 2).then(|| [p[0], p[1]])
    }).unwrap_or_else(|| {
        let mut best = (f32::MIN, [world[0] * 0.5, world[1] * 0.5]);
        let mut y = 40.0;
        while y < world[1] - 40.0 {
            let mut x = 40.0;
            while x < world[0] - 40.0 {
                let c = [x, y];
                let f = flowers.iter().filter(|p| (p[0] - x).powi(2) + (p[1] - y).powi(2) < 50.0 * 50.0).count() as f32;
                let w = water.iter().filter(|p| (p[0] - x).powi(2) + (p[1] - y).powi(2) < 45.0 * 45.0).count() as f32;
                let score = f.min(30.0) + w.min(40.0) * 0.6 + if w > 0.0 && f > 4.0 { 20.0 } else { 0.0 };
                if score > best.0 && land.water(x, y).is_none() && !land.stream(x, y) {
                    best = (score, c);
                }
                x += 12.0;
            }
            y += 12.0;
        }
        best.1
    });
    let near = |list: &Vec<[f32; 2]>, r: f32| -> Vec<[f32; 2]> { list.iter().copied().filter(|p| (p[0] - centre[0]).powi(2) + (p[1] - centre[1]).powi(2) < r * r).collect() };
    let (fl, wa) = (near(&flowers, 70.0), near(&water, 80.0));
    println!("bugs at {centre:?}: {} flowers, {} water spots near ({} flowers, {} water spots on the shard)", fl.len(), wa.len(), flowers.len(), water.len());
    let counts = [14, 9, 40, if wa.is_empty() { 0 } else { 5 }];
    let bugs = insects::Insects::new(assets, &mut scene.objects, fl.clone(), wa.clone(), centre, counts, spacing);
    let walker_def = assets.def("swordsman-run").ok_or("no swordsman-run")?;
    scene.objects.push(Object { tall: 1.0, def: walker_def, paint: 0, pos: centre, turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Free, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
    let walker = scene.objects.len() - 1;
    // the stroll: in from the west, through the flowers, along by the water, out to the east
    let target = |list: &Vec<[f32; 2]>| list.iter().copied().min_by(|a, b| {
        let da = (a[0] - centre[0]).powi(2) + (a[1] - centre[1]).powi(2);
        let db = (b[0] - centre[0]).powi(2) + (b[1] - centre[1]).powi(2);
        da.total_cmp(&db)
    });
    let mut path = vec![[centre[0] - 70.0, centre[1] + 10.0], [centre[0] - 25.0, centre[1]]];
    if let Some(f) = target(&fl) {
        path.push(f);
    }
    if let Some(w) = target(&wa) {
        path.push([w[0], w[1] + 10.0]);
    }
    path.push([centre[0] + 70.0, centre[1] - 10.0]);
    let night = scene.day.is_some_and(|d| !(0.24..0.72).contains(&d));
    let walk = BugWalk { land, bugs, walker, path, leg: 0, pos: [0.0; 2], spacing, pause: 0.0, wait: 3.0, night, rest: Vec::new(), stirred: 0.0 };
    let mut walk = walk;
    walk.pos = walk.path[0];
    scene.focus = centre;
    setup.play = Some(Box::new(walk));
    setup.scale = 3.0;
    Ok(setup)
}

/// Everything together (Heph 2026-12-18: "a flowery meadow with bugs and trees, lit and softened, with our monk
/// wandering around in it ... make sure the environment reacts to her - grass bends, butterflies flutter"): the
/// shard's meadow by the water, thick with flowers, the Monk strolling from flower to flower and down to the bank,
/// stopping to stand in her idle; her braids and sashes are chains; grass and flowers lean away from her and bugs
/// scatter and come back. Film with SOFT=3 for the diorama lens.
fn meadow(assets: &Assets, args: &Args) -> Result<Setup, String> {
    use susuki::scene::{Motion, Object, Wind};
    let mut setup = shard_view(assets, args)?;
    let land: &'static land::Land = Box::leak(Box::new(land::Land::load(&susuki::app::var("SHARD").unwrap_or_else(|_| "out/shard-7.bin".into()))?));
    let spacing = app::tilted(setup.tilt).1;
    let scene = &mut setup.scene;
    let world = scene.world;
    if let Some(d) = assets.def("swordsman-idle") {
        scene.objects.retain(|o| o.def != d);
    }
    let dry = |x: f32, y: f32| land.top(x, y) > 0.0 && land.water(x, y).is_none() && !land.stream(x, y);
    let mut water = Vec::new();
    let mut y = 2.0;
    while y < world[1] {
        let mut x = 2.0;
        while x < world[0] {
            if land.water(x, y).is_some() || land.top(x, y) > 0.0 && land.stream(x, y) {
                water.push([x, y]);
            }
            x += 4.0;
        }
        y += 4.0;
    }
    let falls: Vec<[f32; 2]> = land.falls(4.0).iter().map(|f| f.0).collect();
    // the middle: open ground with water close by, few trees on it
    let tree_defs: Vec<usize> = ecology::TREES.iter().filter_map(|t| assets.def(t.id)).collect();
    let trees: Vec<[f32; 2]> = scene.objects.iter().filter(|o| tree_defs.contains(&o.def)).map(|o| o.pos).collect();
    let centre = susuki::app::var("MEADOW_AT").ok().and_then(|v| {
        let p: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        (p.len() == 2).then(|| [p[0], p[1]])
    }).unwrap_or_else(|| {
        let mut best = (f32::MIN, [world[0] * 0.5, world[1] * 0.5]);
        let mut y = 60.0;
        while y < world[1] - 60.0 {
            let mut x = 60.0;
            while x < world[0] - 60.0 {
                let within = |list: &Vec<[f32; 2]>, r: f32| list.iter().filter(|p| (p[0] - x).powi(2) + (p[1] - y).powi(2) < r * r).count() as f32;
                let (w, t, t_far) = (within(&water, 55.0), within(&trees, 90.0), within(&trees, 170.0));
                let mut open = 0.0;
                for k in 0..24 {
                    let a = k as f32 * 0.2618;
                    for r in [20.0f32, 40.0, 60.0] {
                        open += dry(x + r * a.cos(), y + r * a.sin()) as u8 as f32;
                    }
                }
                let mut void = 0.0;
                for k in 0..24 {
                    let a = k as f32 * 0.2618;
                    for r in [70.0f32, 130.0, 190.0] {
                        void += (land.top(x + r * a.cos(), y + r * a.sin()) <= 0.0) as u8 as f32;
                    }
                }
                let w_near = within(&water, 38.0);
                let score = open + w_near.min(45.0) * 1.2 + (w * 0.3).min(20.0) - (w - 110.0).max(0.0) * 0.4 - t * 4.0 + t_far.min(6.0) * 3.0 - void * 12.0 + within(&falls, 60.0).min(2.0) * 80.0;
                if score > best.0 && dry(x, y) {
                    best = (score, [x, y]);
                }
                x += 10.0;
            }
            y += 10.0;
        }
        // (Heph 2026-12-18: "move our test 128 pixels north so the trees dont block all the action")
        println!("meadow: best spot {:?}, used 128 px north of it", best.1);
        [best.1[0], best.1[1] - 128.0]
    });
    let rnd = |n: u32, salt: u32| -> f32 {
        let mut h = n.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        (h & 0xFFFF) as f32 / 65536.0
    };
    // open the meadow up: most of the small growth near the middle goes, so the ground shows and what is left
    // reads as clusters (the eye needs rest between them)
    {
        let defs = &assets.defs;
        scene.objects.retain(|o| {
            let def = &defs[o.def];
            let d = ((o.pos[0] - centre[0]).powi(2) + (o.pos[1] - centre[1]).powi(2)).sqrt();
            let small = def.top < 20 && !def.id.starts_with("shard-");
            // kept in drifts: a slow noise decides where growth stays thick
            let drift = ((o.pos[0] * 0.045).sin() + (o.pos[1] * 0.052 + 1.3).sin() + ((o.pos[0] + o.pos[1]) * 0.031).sin()) / 3.0;
            let keep = if drift > 0.25 { 0.75 } else { 0.16 };
            !small || d > 170.0 || rnd((o.pos[0] * 7.0) as u32 ^ ((o.pos[1] * 13.0) as u32) << 12, 21) < keep
        });
    }
    // flowers round the middle: patches of one kind and colour, as they seed
    let mut flowers: Vec<[f32; 2]> = Vec::new();
    let kinds = ["flowers", "grown-daisy", "grown-lupine", "flowers", "grown-sunflower", "flowers"];
    for patch in 0..15u32 {
        let (a, r) = (rnd(patch, 1) * 6.283, 12.0 + 95.0 * rnd(patch, 2).sqrt());
        let mid = [centre[0] + r * a.cos(), centre[1] + r * a.sin()];
        let id = kinds[patch as usize % kinds.len()];
        let Some(def) = assets.def(id) else { continue };
        let paint = if id == "flowers" { patch as usize / 2 % 3 } else { 0 };
        let count = if id == "grown-sunflower" { 3 } else { 10 + (rnd(patch, 3) * 9.0) as u32 };
        for k in 0..count {
            let (a, r) = (rnd(patch * 97 + k, 4) * 6.283, 11.0 * rnd(patch * 97 + k, 5).sqrt());
            let p = [mid[0] + r * a.cos(), mid[1] + r * a.sin()];
            if !dry(p[0], p[1]) || trees.iter().any(|t| (t[0] - p[0]).powi(2) + (t[1] - p[1]).powi(2) < 36.0) {
                continue;
            }
            scene.objects.push(Object { tall: seeded_tall(p), def, paint, pos: p, turn: rnd(patch * 97 + k, 6) * 6.283, alt: land.stand(p[0], p[1]) * spacing, phase: 0.0, motion: Motion::Still, sway: Some(0.8), flash: 0.0, solid: None, scale: 1.0 });
            flowers.push(p);
        }
    }
    // COMPOSE=1: one thing loud at a time. Open lawn first, then a few big drifts of one kind each, boulders in a
    // few groups, and nothing tall standing between the camera and the player
    if susuki::app::var("COMPOSE").is_ok_and(|v| v != "0") {
        compose_meadow(assets, scene, centre, &trees, &tree_defs, &mut flowers, spacing, &|x, y| dry(x, y), &|x, y| land.stand(x, y));
    }
    // everything small that grows near her leans in the wind and away from her
    for o in scene.objects.iter_mut() {
        let def = &assets.defs[o.def];
        if o.sway.is_none() && def.top < 20 && !tree_defs.contains(&o.def) && !def.id.starts_with("shard-") {
            o.sway = Some(def.sway.max(0.7));
        }
    }
    scene.wind = Wind { dir: [1.0, 0.3], strength: 0.16, gust_len: 150.0, gust_speed: 45.0 };
    let near = |list: &Vec<[f32; 2]>, r: f32| -> Vec<[f32; 2]> { list.iter().copied().filter(|p| (p[0] - centre[0]).powi(2) + (p[1] - centre[1]).powi(2) < r * r).collect() };
    let (fl, wa) = (near(&flowers, 90.0), near(&water, 100.0));
    if let Some(w) = wa.iter().min_by(|a, b| ((a[0] - centre[0]).powi(2) + (a[1] - centre[1]).powi(2)).total_cmp(&((b[0] - centre[0]).powi(2) + (b[1] - centre[1]).powi(2)))) {
        println!("nearest water {w:?}: lake {:?} stream {}", land.water(w[0], w[1]), land.stream(w[0], w[1]));
    }
    println!("meadow at {centre:?}: {} flowers, {} water spots near", fl.len(), wa.len());
    let bugs = insects::Insects::new(assets, &mut scene.objects, fl.clone(), wa.clone(), centre, [16, 18, 0, if wa.is_empty() { 0 } else { 6 }], spacing);
    // the Monk: her walk and her idle (one of them parked out of sight), and her four chains
    let mut put = |id: &str| -> Result<usize, String> {
        let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        scene.objects.push(Object { tall: 1.0, def, paint: 0, pos: centre, turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Free, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
        Ok(scene.objects.len() - 1)
    };
    let (mut walk, mut idle) = (put("person-monk-walk")?, put("person-monk-idle")?);
    let _ = &mut put;
    let mut strands = Vec::new();
    for s in 0..4 {
        let braid = s < 2;
        let sizes: &[f32] = if braid { &people::BRAID } else { &people::SASH };
        let mut links = Vec::new();
        for k in 0..sizes.len() {
            links.push(put(&format!("person-monk-{}-{k}", if braid { "braid" } else { "sash" }))?);
        }
        strands.push(Strand::new(links, sizes, people::LINK_GAP, if braid { 4.6 } else { 4.2 }, if braid { 24.0 } else { 13.0 }));
    }
    let walk_roots: Vec<[[f32; 3]; 4]> = (0..8).map(|k| people::monk_roots(&people::gait(k, &people::GRACE))).collect();
    let idle_roots: Vec<[[f32; 3]; 4]> = (0..people::stance_frames("monk")).map(|k| people::monk_roots(&people::Pose { tail: false, ..people::stance("monk", k) })).collect();
    // her round: flowers near and far, the bank, back again; only ways that stay on dry ground
    let mut stops = vec![centre];
    let mut want: Vec<[f32; 2]> = Vec::new();
    for k in 0..40u32 {
        let (a, r) = (rnd(k, 11) * 6.283, 18.0 + 50.0 * rnd(k, 12));
        want.push([centre[0] + r * a.cos(), centre[1] + r * a.sin()]);
    }
    let clear = |a: [f32; 2], b: [f32; 2]| (0..=20).all(|i| {
        let t = i as f32 / 20.0;
        dry(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
    });
    for w in want {
        let last = *stops.last().unwrap();
        let d = ((w[0] - last[0]).powi(2) + (w[1] - last[1]).powi(2)).sqrt();
        if d > 28.0 && clear(last, w) && stops.len() < 7 {
            stops.push(w);
        }
    }
    if stops.len() < 2 {
        stops.push([centre[0] + 20.0, centre[1]]);
    }
    // MEADOW_CAST=1: the Black Mage stands in the meadow and casts (Heph: "lets see how a bm's spells look in
    // situ"); the grass is flattened along his blast, the bugs flee it, the camera stays on him
    let mut mage = None;
    // PLAY=1: the chosen character (MEADOW_CAST, the Monk if none) is walked about with the joypad and casts where
    // it stands at a button
    let played = susuki::app::var("PLAY").is_ok_and(|v| v != "0");
    let who = susuki::app::var("MEADOW_CAST").unwrap_or_else(|_| if played { "monk".into() } else { String::new() });
    let mut player = None;
    if played {
        let class = match who.as_str() { "monk" => None, "rm" => Some("red-mage"), "wm" => Some("white-mage"), "fighter" => Some("fighter"), "fighter-gold" => Some("fighter-gold"), _ => Some("black-mage") };
        let (pw, pi) = match class {
            Some(c) => (put(&format!("person-{c}-walk"))?, put(&format!("person-cast-{c}"))?),
            None => (walk, idle),
        };
        // what stands in the way of feet and of spells: trunks, and boulders by their size
        let mut blocks: Vec<([f32; 2], f32, f32)> = trees.iter().map(|t| (*t, 8.0, 999.0)).collect();
        let mut plants = Vec::new();
        for (n, o) in scene.objects.iter().enumerate() {
            let def = &assets.defs[o.def];
            if def.id.starts_with("grown-boulder") || def.id.starts_with("grown-mossrock") {
                blocks.push((o.pos, def.w as f32 * 0.36 * o.scale.max(0.1), def.count as f32 * o.scale.max(0.1)));
            } else if def.id.starts_with("grown-") && def.top < 20 {
                plants.push(n);
            }
        }
        // the Fighter (Heph 2026-12-19: "Add the warrior to my preview set so I can check silver vs gold") has no moves
        // yet: he is the meadow's own walker, as the Monk is, without her chains
        let fighter = who.starts_with("fighter");
        if fighter {
            for o in [walk, idle] {
                scene.objects[o].pos = AWAY;
            }
            for strand in &strands {
                for &o in &strand.objects {
                    scene.objects[o].pos = AWAY;
                }
            }
            strands.clear();
            walk = pw;
            idle = pi;
        }
        player = Some(Player { walk: pw, idle: pi, monk: class.is_none() || fighter, busy: None, park: 0.0, moving: false, blocks, plants, aimed: Vec::new(), clock: 0.0, aim: 0.0, pivot: [0.0, 0.0] });
    }
    if !who.is_empty() && !who.starts_with("fighter") {
        let mut at = [centre[0] - 64.0, centre[1] + 34.0];
        for k in 0..60u32 {
            let p = [centre[0] - 64.0 + (rnd(k, 31) - 0.5) * 40.0, centre[1] + 34.0 + (rnd(k, 32) - 0.5) * 40.0];
            if (0..6).all(|j| dry(p[0] + j as f32 * 16.0, p[1])) {
                at = p;
                break;
            }
        }
        if played {
            at = centre;
        }
        let first = scene.objects.len();
        let spell = if who == "monk" {
            Caster::Monk(MonkCast::parts(assets, &mut scene.objects, [at[0] + 14.0, at[1]])?)
        } else if who == "rm" {
            Caster::Red(RedCast::parts(assets, &mut scene.objects, [at[0] + 20.0, at[1]])?)
        } else if who == "wm" {
            Caster::White(Bless::parts(assets, &mut scene.objects, [at[0] + 44.0, at[1]])?)
        } else {
            Caster::Black(spell_parts(assets, &mut scene.objects, at)?)
        };
        mage = Some((spell, first, scene.objects.len(), 0.0f32));
    }
    scene.focus = centre;
    let night = scene.day.is_some_and(|d| !(0.24..0.72).contains(&d));
    setup.play = Some(Box::new(Meadow { mage, land, bugs, walk, idle, strands, walk_roots, idle_roots, stops, leg: 0, pos: centre, turn: 0.0, rest: 2.0, t: 0.0, spacing, night, look: centre, player }));
    setup.scale = 3.0;
    Ok(setup)
}

/// See COMPOSE in `meadow`.
#[allow(clippy::too_many_arguments)]
fn compose_meadow(assets: &Assets, scene: &mut Scene, centre: [f32; 2], trees: &[[f32; 2]], tree_defs: &[usize], flowers: &mut Vec<[f32; 2]>, spacing: f32, dry: &dyn Fn(f32, f32) -> bool, stand: &dyn Fn(f32, f32) -> f32) {
    use susuki::scene::{Motion, Object};
    let h = |x: i32, y: i32, salt: u32| -> f32 {
        let mut h = (x as u32).wrapping_mul(0x9E37_79B9) ^ (y as u32).wrapping_mul(0x85EB_CA6B) ^ salt.wrapping_mul(0xC2B2_AE35);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        (h & 0xFFFF) as f32 / 65536.0
    };
    // value noise, smooth, 0..1
    let noise = |x: f32, y: f32, size: f32, salt: u32| -> f32 {
        let (u, v) = (x / size, y / size);
        let (i, j) = (u.floor(), v.floor());
        let (s, t) = (u - i, v - j);
        let (s, t) = (s * s * (3.0 - 2.0 * s), t * t * (3.0 - 2.0 * t));
        let (i, j) = (i as i32, j as i32);
        let top = h(i, j, salt) * (1.0 - s) + h(i + 1, j, salt) * s;
        let low = h(i, j + 1, salt) * (1.0 - s) + h(i + 1, j + 1, salt) * s;
        top * (1.0 - t) + low * t
    };
    let reach = 460.0;
    let far = |p: [f32; 2]| ((p[0] - centre[0]).powi(2) + (p[1] - centre[1]).powi(2)).sqrt();
    let defs = &assets.defs;
    scene.objects.retain(|o| {
        let def = &defs[o.def];
        let d = far(o.pos);
        if d > reach {
            return true;
        }
        if tree_defs.contains(&o.def) {
            let (dx, dy) = (o.pos[0] - centre[0], o.pos[1] - centre[1]);
            return !(dy > -20.0 && dy < 250.0 && dx.abs() < 80.0) && d > 45.0;
        }
        if def.id.starts_with("grown-boulder") || def.id.starts_with("grown-mossrock") {
            return d > 60.0 && noise(o.pos[0], o.pos[1], 95.0, 7) > 0.76;
        }
        !(def.top < 20 && !def.id.starts_with("shard-"))
    });
    flowers.clear();
    let mut plant = |scene: &mut Scene, id: &str, paint: usize, p: [f32; 2], salt: i32| {
        let Some(def) = assets.def(id) else { return };
        let r = h(p[0] as i32 * 3 + salt, p[1] as i32 * 5, 31);
        scene.objects.push(Object { tall: seeded_tall(p), def, paint, pos: p, turn: r * 6.283, alt: stand(p[0], p[1]) * spacing, phase: 0.0, motion: Motion::Still, sway: Some(0.8), flash: 0.0, solid: None, scale: 1.0 });
    };
    let clear = |p: [f32; 2]| dry(p[0], p[1]) && trees.iter().all(|t| (t[0] - p[0]).powi(2) + (t[1] - p[1]).powi(2) > 49.0);
    // tall grass in big masses, nothing between them
    let step = 6.6;
    let n = (reach / step) as i32;
    for j in -n..=n {
        for i in -n..=n {
            let p = [centre[0] + (i as f32 + h(i, j, 1) - 0.5) * step, centre[1] + (j as f32 + h(i, j, 2) - 0.5) * step];
            let d = far(p);
            if d > reach || d < 34.0 || !clear(p) {
                continue;
            }
            let mass = noise(p[0], p[1], 85.0, 3) * 0.75 + noise(p[0], p[1], 32.0, 4) * 0.25;
            if mass > 0.585 {
                // one colour to a mass: green mostly, some gold, some blue-green (the plain painted grass: the grown
                // kind has pale seed heads, which turn to speckle when it stands this thick)
                let kind = noise(p[0], p[1], 150.0, 8);
                plant(scene, "grass", if kind > 0.62 { 1 } else if kind < 0.36 { 2 } else { 0 }, p, i);
            }
        }
    }
    // flowers: a few drifts, one kind and one colour to each, set apart from each other
    let beds: [(&str, usize, f32, f32, f32); 6] = [("grown-lupine", 0, -92.0, -38.0, 30.0), ("flowers", 0, 84.0, 46.0, 26.0), ("grown-daisy", 0, 40.0, -96.0, 28.0), ("grown-daisy", 0, -150.0, 95.0, 34.0), ("grown-lupine", 0, 190.0, -60.0, 32.0), ("flowers", 1, -40.0, 170.0, 28.0)];
    for (n, (id, paint, x, y, size)) in beds.iter().enumerate() {
        let count = (size * size / 14.0) as i32;
        for k in 0..count {
            let (a, r) = (h(k, n as i32, 11) * 6.283, size * h(k, n as i32, 12).sqrt());
            let p = [centre[0] + x + r * a.cos() * 1.5, centre[1] + y + r * a.sin() * 0.8];
            if clear(p) {
                plant(scene, id, *paint, p, k);
                flowers.push(p);
            }
        }
    }
}

/// The wind at a place, as slices.wgsl bends the grass by it (the same gusts rolling downwind), 0..strength along
/// its direction: what hair and cloth feel too (Heph 2026-12-18: "we have wind, which hair and clothes should
/// respect").
fn wind_at(scene: &Scene, at: [f32; 2]) -> [f32; 2] {
    let w = scene.wind;
    let len = (w.dir[0] * w.dir[0] + w.dir[1] * w.dir[1]).sqrt().max(1e-6);
    let dir = [w.dir[0] / len, w.dir[1] / len];
    let (along, across) = (at[0] * dir[0] + at[1] * dir[1], -at[0] * dir[1] + at[1] * dir[0]);
    let u = (along - scene.time * w.gust_speed) / w.gust_len.max(1.0);
    let v = across / w.gust_len.max(1.0);
    let gust = 0.5 + 0.3 * (6.2832 * (u + 0.12 * (3.7 * v).sin())).sin() + 0.2 * (6.2832 * (2.3 * u + 0.6 * v) + 1.7).sin();
    [dir[0] * w.strength * gust, dir[1] * w.strength * gust]
}

/// Who casts in the meadow (MEADOW_CAST): the Black Mage (1 or bm), the White Mage (wm).
enum Caster {
    Black(Spell),
    White(Bless),
    Red(RedCast),
    Monk(MonkCast),
}

impl Caster {
    fn step(&mut self, scene: &mut Scene, dt: f32) {
        match self {
            Caster::Black(s) => s.step(scene, dt),
            Caster::White(b) => b.step(scene, dt),
            Caster::Red(r) => r.step(scene, dt),
            Caster::Monk(m) => m.step(scene, dt),
        }
    }
    fn at(&self) -> [f32; 2] {
        match self {
            Caster::Black(s) => s.at,
            Caster::White(b) => b.at,
            Caster::Red(r) => r.pos(),
            Caster::Monk(m) => m.pos().0,
        }
    }
    fn t(&self) -> f32 {
        match self {
            Caster::Black(s) => s.t,
            Caster::White(b) => b.t,
            Caster::Red(r) => r.t,
            Caster::Monk(m) => m.t,
        }
    }
    fn set_t(&mut self, t: f32) {
        match self {
            Caster::Black(s) => s.t = t,
            Caster::White(b) => b.t = t,
            Caster::Red(r) => r.t = t,
            Caster::Monk(m) => m.t = t,
        }
    }
    /// Seconds one pass of the casting takes.
    fn span(&self) -> f32 {
        match self {
            Caster::Black(_) | Caster::White(_) => people::CAST_FRAMES as f32 / people::CAST_FPS,
            Caster::Red(_) => people::RED_FRAMES as f32 / people::RED_FPS,
            Caster::Monk(_) => people::KATA_FRAMES as f32 / people::KATA_FPS,
        }
    }
    /// The moves there are to pick from, each as (start, end, where the clock waits afterwards) on the caster's
    /// clock: the Black Mage's lightning, fire and cold and the White Mage's Bless, Fear, Heal and Cleanse are a
    /// pass each; the Monk's Flying Leap, Burning Fist and Death Strike and the Red Mage's Shield, Smite and
    /// Heroism are stretches of their one routine (Heph 2026-12-18: "separate the magic and get buttons for each").
    fn moves(&self) -> Vec<(f32, f32, f32)> {
        let span = self.span();
        match self {
            Caster::Black(_) => (0..3).map(|k| (k as f32 * span, (k + 1) as f32 * span, k as f32 * span)).collect(),
            Caster::White(_) => (0..4).map(|k| (k as f32 * span, (k + 1) as f32 * span, k as f32 * span)).collect(),
            Caster::Red(_) => vec![(0.0, 3.55, 0.0), (2.9, 4.6, 0.0), (4.3, span, 0.0)],
            Caster::Monk(_) => vec![(0.0, 2.25, 0.0), (2.0, 3.3, 0.0), (3.0, span, 0.0)],
        }
    }
    /// Only move `n`'s magic shows from here on (the routines of the Red Mage and the Monk overlap theirs).
    fn only(&mut self, n: usize) {
        match self {
            Caster::Red(r) => r.only = Some(n),
            Caster::Monk(m) => m.only = Some(n),
            _ => {}
        }
    }
    /// The caster now stands at `at`. `cast`: a casting starts here, so the spell's volume comes along (emptied).
    fn move_to(&mut self, at: [f32; 2], cast: bool) {
        match self {
            Caster::Black(s) => {
                if cast {
                    s.fire.carry([at[0] - s.fire_at[0], at[1] - s.fire_at[1]]);
                    s.fire_at = at;
                }
                s.at = at;
            }
            Caster::White(b) => {
                if cast {
                    b.vol.carry([at[0] - b.vol_at[0], at[1] - b.vol_at[1]]);
                    b.vol_at = at;
                    b.only = None;
                }
                b.at = at;
            }
            Caster::Red(r) => r.at = at,
            Caster::Monk(m) => m.at = at,
        }
    }
    /// The objects that are the caster's own body, hair and cloth (not the spell's).
    fn body(&self) -> Vec<usize> {
        let links = |strands: &Vec<Strand>| strands.iter().flat_map(|s| s.objects.iter().copied()).collect::<Vec<usize>>();
        match self {
            Caster::Black(s) => s.mages.iter().copied().chain(links(&s.strands)).collect(),
            Caster::White(b) => std::iter::once(b.mage).chain(links(&b.strands)).collect(),
            Caster::Red(r) => vec![r.obj],
            Caster::Monk(m) => std::iter::once(m.obj).chain(links(&m.strands)).collect(),
        }
    }
}

/// Somebody at the controls in the meadow (PLAY=1): a joypad walks the chosen character about, the action
/// buttons start a casting where they stand (Heph 2026-12-18: "a character selector, a virtual joypad, and some
/// action buttons").
struct Player {
    /// The walk and the idle of whoever is played (the Monk's own are the meadow's, with her chains).
    walk: usize,
    idle: usize,
    monk: bool,
    /// A casting is running: the time on the caster's clock it ends at.
    busy: Option<f32>,
    /// Where the caster's clock waits between castings: the start of the last pass, so what it left behind
    /// (smoke, frost) stays what it was.
    park: f32,
    moving: bool,
    /// Tree trunks and boulders: where, how wide (px), how tall (slices). Not walked through, and they stop a spell.
    blocks: Vec<([f32; 2], f32, f32)>,
    /// Small plants (their objects): fire burns them away.
    plants: Vec<usize>,
    /// Where each of the caster's things was last put after turning it to his aim (see `Meadow::run`).
    aimed: Vec<[f32; 2]>,
    /// The way the casting under way is turned (every class's moves are made along +x), and the spot it is turned about.
    aim: f32,
    pivot: [f32; 2],
    /// `--bench` only: the stand-in player's clock.
    clock: f32,
}

struct Meadow {
    /// The Black Mage casting here: his spell, the range of objects that are his, and the height added to them.
    mage: Option<(Caster, usize, usize, f32)>,
    land: &'static land::Land,
    bugs: insects::Insects,
    walk: usize,
    idle: usize,
    strands: Vec<Strand>,
    walk_roots: Vec<[[f32; 3]; 4]>,
    idle_roots: Vec<[[f32; 3]; 4]>,
    stops: Vec<[f32; 2]>,
    leg: usize,
    pos: [f32; 2],
    turn: f32,
    /// Seconds left standing at a stop.
    rest: f32,
    t: f32,
    spacing: f32,
    night: bool,
    /// Where the camera looks: it follows her a little behind, so the picture drifts, never jerks.
    look: [f32; 2],
    /// PLAY=1: somebody is at the controls.
    player: Option<Player>,
}

impl Meadow {
    /// `--bench` with PLAY=1: a stand-in at the controls, who walks a square and tries each action in turn.
    fn stand_in(&mut self, dt: f32) -> Keys {
        let moves = self.mage.as_ref().map_or(vec![(0.0, 4.0, 0.0)], |m| m.0.moves());
        let (span, passes) = (moves.iter().map(|m| m.1 - m.0).fold(0.0, f32::max), moves.len());
        let pl = self.player.as_mut().unwrap();
        pl.clock += dt;
        let cycle = 1.6 + span + 0.8;
        let (k, u) = ((pl.clock / cycle) as usize, pl.clock % cycle);
        let dir = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]][k % 4];
        let press = u >= 1.5 && u - dt < 1.5;
        let n = k % passes;
        Keys { mv: if u < 1.3 { dir } else { [0.0, 0.0] }, primary: press && n == 0, secondary: press && n == 1, sprint: false, skills: [press && n == 2, press && n == 3, press && n == 4] }
    }
    /// Where a body can stand: dry ground, clear of tree trunks, and no cliff between here and there.
    fn free(&self, from: [f32; 2], to: [f32; 2]) -> bool {
        let l = self.land;
        let dry = l.top(to[0], to[1]) > 0.0 && l.water(to[0], to[1]).is_none();
        let level = (l.stand(to[0], to[1]) - l.stand(from[0], from[1])).abs() < 5.0;
        let trunk = self.player.as_ref().is_some_and(|p| p.blocks.iter().any(|(t, r, _)| {
            let (was, now) = ((t[0] - from[0]).powi(2) + (t[1] - from[1]).powi(2), (t[0] - to[0]).powi(2) + (t[1] - to[1]).powi(2));
            // (whoever is already inside a trunk's ring may still walk out of it)
            now < (r + 3.0) * (r + 3.0) && now < was
        }));
        dry && level && !trunk
    }
}

impl Play for Meadow {
    fn update(&mut self, scene: &mut Scene, _assets: &Assets, keys: &Keys, _cam_angle: f32, dt: f32) {
        let keys = self.player.is_some().then(|| Keys { mv: keys.mv, primary: keys.primary, secondary: keys.secondary, sprint: keys.sprint, skills: keys.skills });
        self.run(scene, keys, dt);
    }
    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, _cam_angle: f32, dt: f32) {
        let keys = self.player.is_some().then(|| self.stand_in(dt));
        self.run(scene, keys, dt);
    }
    fn fixed_camera(&self) -> bool {
        self.player.is_some()
    }
    fn done(&self) -> bool {
        self.t > 60.0
    }
    fn report(&self, _cut: bool) -> bool {
        println!("the monk wandered the meadow for {:.1} s, {} stops", self.t, self.stops.len());
        true
    }
    fn focus(&self) -> [f32; 2] {
        let alt = self.land.stand(self.pos[0], self.pos[1]);
        [self.look[0], self.look[1] - alt * self.spacing / 0.75]
    }
}

impl Meadow {
    fn run(&mut self, scene: &mut Scene, keys: Option<Keys>, dt: f32) {
        const SPEED: f32 = 15.0;
        self.t += dt;
        if let Some(keys) = &keys {
            // the caster's clock: a casting that is through hands the body back to the walker; between castings the
            // clock waits where the last pass began
            let mut started = false;
            if let (Some(pl), Some((spell, ..))) = (&mut self.player, &mut self.mage) {
                if pl.busy.is_some_and(|end| spell.t() + dt >= end) {
                    pl.busy = None;
                    let (at, (sn, cs)) = (spell.at(), pl.aim.sin_cos());
                    let d = [at[0] - pl.pivot[0], at[1] - pl.pivot[1]];
                    self.pos = [pl.pivot[0] + d[0] * cs - d[1] * sn, pl.pivot[1] + d[0] * sn + d[1] * cs];
                }
                if pl.busy.is_none() {
                    pl.pivot = self.pos;
                    spell.set_t(pl.park);
                    spell.move_to(self.pos, false);
                    let n = [keys.primary, keys.secondary, keys.skills[0], keys.skills[1], keys.skills[2]].iter().position(|&b| b);
                    let moves = spell.moves();
                    if let Some(n) = n.filter(|&n| n < moves.len()) {
                        let (from, to, park) = moves[n];
                        spell.only(n);
                        spell.move_to(self.pos, true);
                        spell.set_t(from);
                        // every move goes the way its caster faces (Heph 2026-12-19)
                        // (the White Mage's castings are made facing the camera, the others' along +x)
                        pl.aim = self.turn + if matches!(spell, Caster::White(_)) { 0.0 } else { std::f32::consts::FRAC_PI_2 };
                        if let Caster::Black(s) = spell {
                            // it goes the way he faces, and the world is in its way: ground that rises, boulders, trunks
                            s.aim = self.turn + std::f32::consts::FRAC_PI_2;
                            let (sn, cs) = s.aim.sin_cos();
                            let (at, land) = (self.pos, self.land);
                            let floor = land.stand(at[0], at[1]) + 1.5;
                            let near: Vec<([f32; 2], f32, f32)> = pl.blocks.iter().filter(|b| (b.0[0] - at[0]).powi(2) + (b.0[1] - at[1]).powi(2) < 230.0 * 230.0).map(|b| (b.0, b.1, b.2 + land.stand(b.0[0], b.0[1]) - floor)).collect();
                            s.fire.walls(&|p: [f32; 3]| {
                                let d = [p[0] - at[0], p[1] - at[1]];
                                let w = [at[0] + d[0] * cs - d[1] * sn, at[1] + d[0] * sn + d[1] * cs];
                                // (not right round him: he does not cast into his own feet)
                                d[0] * d[0] + d[1] * d[1] > 100.0 && (land.stand(w[0], w[1]) - floor > p[2] + 1.0 || near.iter().any(|(b, r, h)| p[2] < *h && (b[0] - w[0]).powi(2) + (b[1] - w[1]).powi(2) < r * r))
                            });
                        }
                        // (part way through a routine she may have travelled: it is set so that she is here now)
                        let there = spell.at();
                        spell.move_to([2.0 * self.pos[0] - there[0], 2.0 * self.pos[1] - there[1]], false);
                        pl.park = park;
                        pl.busy = Some(to - 0.03);
                        started = true;
                    }
                }
            }
            let busy = started || self.player.as_ref().is_some_and(|p| p.busy.is_some());
            let len = (keys.mv[0] * keys.mv[0] + keys.mv[1] * keys.mv[1]).sqrt();
            let moving = !busy && len > 0.2;
            if moving {
                let k = (if keys.sprint { 70.0 } else { 44.0 }) * dt / len.max(1.0);
                let step = [keys.mv[0] * k, keys.mv[1] * k];
                // blocked straight on, she slides along whatever is in the way
                for by in [step, [step[0], 0.0], [0.0, step[1]]] {
                    let to = [self.pos[0] + by[0], self.pos[1] + by[1]];
                    if (by[0] != 0.0 || by[1] != 0.0) && self.free(self.pos, to) {
                        self.pos = to;
                        break;
                    }
                }
                let want = susuki::scene::facing(step);
                let mut by = want - self.turn;
                while by > std::f32::consts::PI { by -= std::f32::consts::TAU; }
                while by < -std::f32::consts::PI { by += std::f32::consts::TAU; }
                self.turn += by * (dt * 12.0).min(1.0);
            }
            if let Some(pl) = &mut self.player {
                pl.moving = moving;
            }
            self.rest = if moving { 0.0 } else { 1.0 };
        }
        let walking = self.rest <= 0.0;
        if keys.is_some() {
        } else if walking {
            let to = self.stops[(self.leg + 1) % self.stops.len()];
            let d = [to[0] - self.pos[0], to[1] - self.pos[1]];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if len <= SPEED * dt {
                self.pos = to;
                self.leg = (self.leg + 1) % self.stops.len();
                self.rest = 3.0;
            } else {
                self.pos = [self.pos[0] + d[0] / len * SPEED * dt, self.pos[1] + d[1] / len * SPEED * dt];
                // she turns into her way over a few steps
                let want = susuki::scene::facing(d);
                let mut by = want - self.turn;
                while by > std::f32::consts::PI { by -= std::f32::consts::TAU; }
                while by < -std::f32::consts::PI { by += std::f32::consts::TAU; }
                self.turn += by * (dt * 5.0).min(1.0);
            }
        } else {
            self.rest -= dt;
            // standing, she turns to face the camera's side
            let mut by = 0.0 - self.turn;
            while by > std::f32::consts::PI { by -= std::f32::consts::TAU; }
            while by < -std::f32::consts::PI { by += std::f32::consts::TAU; }
            self.turn += by * (dt * 2.5).min(1.0);
        }
        // a little above the ground the terrain draws between its cells, so her feet are not sunk in it
        let alt = self.land.stand(self.pos[0], self.pos[1]) + 1.5;
        let (shown, hidden) = if walking { (self.walk, self.idle) } else { (self.idle, self.walk) };
        scene.objects[hidden].pos = AWAY;
        let o = &mut scene.objects[shown];
        o.pos = self.pos;
        o.turn = self.turn;
        o.alt = alt * self.spacing;
        let roots = if walking { &self.walk_roots } else { &self.idle_roots };
        let f = self.t * if walking { 8.0 } else { people::STANCE_FPS as f32 };
        let (k, u) = (f.floor() as usize % roots.len(), f.fract());
        let next = (k + 1) % roots.len();
        let (sn, cs) = self.turn.sin_cos();
        for (s, strand) in self.strands.iter_mut().enumerate() {
            let (a, b) = (roots[k][s], roots[next][s]);
            let r = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u];
            let root = [self.pos[0] + r[0] * cs - r[1] * sn, self.pos[1] + r[0] * sn + r[1] * cs, r[2] + alt];
            // the wind that bends the grass lifts her braids, and her sashes (lighter) more
            let w = wind_at(scene, self.pos);
            let k = if s < 2 { 900.0 } else { 1500.0 };
            strand.force = [w[0] * k, w[1] * k, (w[0] * w[0] + w[1] * w[1]).sqrt() * k * 0.25];
            strand.step(scene, root, self.pos, self.turn, self.spacing, dt);
        }
        // the grass and flowers part round her feet
        scene.pushers.clear();
        scene.pusher_alt.clear();
        let mut mobs = Vec::new();
        // (played, the Monk walks and idles as herself between her castings; anyone else has no part of her)
        let herself = self.mage.is_none() || self.player.as_ref().is_some_and(|p| p.monk && p.busy.is_none());
        if herself {
            scene.pushers.push(susuki::scene::Pusher { pos: self.pos, radius: 15.0, strength: 0.9 });
            scene.pusher_alt.push(alt * self.spacing);
            mobs.push(self.pos);
        } else {
            // the mage has the meadow to himself
            scene.objects[self.walk].pos = AWAY;
            scene.objects[self.idle].pos = AWAY;
            for strand in &self.strands {
                for &o in &strand.objects {
                    scene.objects[o].pos = AWAY;
                }
            }
        }
        if let Some((spell, first, last, base)) = &mut self.mage {
            // his spell is made on flat ground: take last frame's lift off his things, let it run, lift them all
            // to where he stands
            for o in &mut scene.objects[*first..*last] {
                o.alt -= *base;
            }
            scene.lights.clear();
            // a spell's light shows at noon too
            scene.lamps_by_day = 1.0;
            if scene.glow.is_none() && susuki::app::var("GLOW").map_or(true, |v| v != "0") {
                scene.glow = Some(Box::default());
            }
            spell.step(scene, dt);
            let mut aim = 0.0;
            let mut about = spell.at();
            if let Some(pl) = &mut self.player {
                // the spell was made along +x: all of it is turned about its caster to the way they aimed. (What the
                // spell did not move this frame is where it was put last frame, and is left there.)
                aim = pl.aim;
                about = pl.pivot;
                let (sn, cs) = aim.sin_cos();
                let turned = |p: [f32; 2]| [about[0] + (p[0] - about[0]) * cs - (p[1] - about[1]) * sn, about[1] + (p[0] - about[0]) * sn + (p[1] - about[1]) * cs];
                pl.aimed.resize(*last - *first, AWAY);
                for (o, was) in scene.objects[*first..*last].iter_mut().zip(pl.aimed.iter_mut()) {
                    if o.pos != *was && o.pos[0] > -800.0 {
                        o.pos = turned(o.pos);
                    }
                    *was = o.pos;
                }
                let bodies: Vec<usize> = match &*spell {
                    Caster::Black(s) => s.mages.iter().chain(&s.rings).copied().collect(),
                    Caster::White(b) => {
                        // (her casting never sets her turn itself)
                        scene.objects[b.mage].turn = 0.0;
                        vec![b.mage]
                    }
                    Caster::Red(r) => vec![r.obj],
                    Caster::Monk(m) => vec![m.obj],
                };
                for m in bodies {
                    scene.objects[m].turn += aim;
                }
                for l in &mut scene.lights {
                    l.pos = turned(l.pos);
                }
                // where fire has just scorched the ground, what grew there is gone
                for m in (if let Caster::Black(s) = &*spell { &s.fire.laid[..] } else { &[] }).iter().filter(|m| m.3 == 0 && m.2 < 0.25) {
                    let (c, r) = (turned(m.0), 13.0 * m.1.max(0.7));
                    for &g in &pl.plants {
                        let o = &mut scene.objects[g];
                        if (o.pos[0] - c[0]).powi(2) + (o.pos[1] - c[1]).powi(2) < r * r {
                            o.pos = AWAY;
                        }
                    }
                }
            }
            let (aim_sn, aim_cs) = aim.sin_cos();
            let raw = spell.at();
            let turned = |p: [f32; 2]| [about[0] + (p[0] - about[0]) * aim_cs - (p[1] - about[1]) * aim_sn, about[1] + (p[0] - about[0]) * aim_sn + (p[1] - about[1]) * aim_cs];
            let at = turned(raw);
            let white = matches!(spell, Caster::White(_));
            *base = (self.land.stand(at[0], at[1]) + 1.5) * self.spacing;
            for o in &mut scene.objects[*first..*last] {
                o.alt += *base;
            }
            if let Some(pl) = &self.player {
                // between castings the caster's own body is put away and the walker stands in for it
                let busy = pl.busy.is_some();
                if !busy {
                    for o in spell.body() {
                        scene.objects[o].pos = AWAY;
                    }
                }
                if !pl.monk {
                    let (shown, hidden) = if pl.moving { (pl.walk, pl.idle) } else { (pl.idle, pl.walk) };
                    scene.objects[hidden].pos = AWAY;
                    let o = &mut scene.objects[shown];
                    o.pos = if busy { AWAY } else { self.pos };
                    o.turn = self.turn;
                    o.alt = *base;
                }
            }
            // the world feels it: the gathering draws the grass in round him, the blast lays it flat along its way
            let phase = spell.t() % (people::CAST_FRAMES as f32 / people::CAST_FPS);
            let times = people::CAST_TIMES;
            mobs.push(at);
            scene.pushers.push(susuki::scene::Pusher { pos: at, radius: 14.0, strength: 0.8 });
            scene.pusher_alt.push(*base);
            if let Caster::Red(r) = spell {
                // each stomp and the chop shove the grass away; the gold lifts it
                let span = people::RED_FRAMES as f32 / people::RED_FPS;
                let rt = r.t % span;
                let [s1, s2, _, chop, a0, a1] = people::RED_TIMES;
                for at_t in [s1, s2] {
                    if rt >= at_t && rt < at_t + 0.3 {
                        scene.pushers.push(susuki::scene::Pusher { pos: at, radius: 34.0, strength: -0.9 });
                    }
                }
                // the bubble presses the grass down under its rim as it swells; the blow flattens a ring where it lands
                let (br, there) = r.bubble();
                if there > 0.3 && br > 20.0 {
                    scene.pushers.push(susuki::scene::Pusher { pos: at, radius: br * 1.1, strength: -0.35 });
                }
                if rt >= chop && rt < chop + 0.5 {
                    scene.pushers.push(susuki::scene::Pusher { pos: [at[0] + 20.0 * aim_cs, at[1] + 20.0 * aim_sn], radius: 20.0 + 30.0 * ((rt - chop) * 4.0).min(1.0), strength: -1.0 });
                }
                if rt >= a0 && rt < a1 {
                    scene.pushers.push(susuki::scene::Pusher { pos: at, radius: 46.0, strength: -0.5 });
                }
            } else if let Caster::Monk(m) = spell {
                for &(p, radius, strength) in &m.forces {
                    let p = turned(p);
                    if strength != 0.0 {
                        scene.pushers.push(susuki::scene::Pusher { pos: p, radius, strength });
                    }
                    mobs.push(p);
                }
            } else if white {
                // hers goes out all round her, gently
                if phase >= times[2] && phase < times[3] + 0.3 {
                    scene.pushers.push(susuki::scene::Pusher { pos: at, radius: 30.0 + 40.0 * ((phase - times[2]) * 2.0).min(1.0), strength: -0.7 });
                }
            } else if phase > times[1] && phase < times[2] {
                scene.pushers.push(susuki::scene::Pusher { pos: [at[0] + 14.0 * aim_cs, at[1] + 14.0 * aim_sn], radius: 34.0, strength: -0.6 });
            } else if phase >= times[2] && phase < times[3] + 0.3 {
                let reach = ((phase - times[2]) * 5.0).min(1.0);
                for k in 1..=5 {
                    let along = 8.0 + k as f32 * 22.0 * reach;
                    let p = [at[0] + along * aim_cs, at[1] + along * aim_sn];
                    // (a force, not a body: the plants lean away but none is trodden flat or seen through)
                    scene.pushers.push(susuki::scene::Pusher { pos: p, radius: 20.0 + 3.0 * k as f32, strength: -1.0 });
                    mobs.push(p);
                }
            }
            let lead = if white || self.player.as_ref().is_some_and(|p| p.busy.is_none()) { 0.0 } else if let Caster::Monk(m) = spell { m.at[0] + MonkCast::LEAP * 0.5 - raw[0] } else if matches!(spell, Caster::Red(_)) { 30.0 } else { 44.0 };
            let quick = if self.player.is_some() { 5.0 } else { 3.0 };
            self.look = [self.look[0] + (at[0] + lead * aim_cs - self.look[0]) * (dt * quick).min(1.0), self.look[1] + (at[1] + lead * aim_sn - self.look[1]) * (dt * quick).min(1.0)];
        }
        let l = self.land;
        let ground = |x: f32, y: f32| l.stand(x, y);
        self.bugs.update(scene, &mobs, &ground, self.night, dt);
        let ease = (dt * 1.6).min(1.0);
        if self.mage.is_none() {
            self.look = [self.look[0] + (self.pos[0] - self.look[0]) * ease, self.look[1] + (self.pos[1] - self.look[1]) * ease];
        }
        let alt = self.land.stand(self.look[0], self.look[1]);
        scene.focus = [self.look[0], self.look[1] - alt * self.spacing / 0.75];
    }
}

struct BugWalk {
    land: &'static land::Land,
    bugs: insects::Insects,
    walker: usize,
    path: Vec<[f32; 2]>,
    leg: usize,
    pos: [f32; 2],
    spacing: f32,
    pause: f32,
    /// Seconds the walker waits at the start, so the bugs are seen settled first.
    wait: f32,
    night: bool,
    /// How far off their paths the bugs were: before the walker came, and the most while it passed.
    rest: Vec<f32>,
    stirred: f32,
}

impl Play for BugWalk {
    fn update(&mut self, scene: &mut Scene, assets: &Assets, _keys: &Keys, cam_angle: f32, dt: f32) {
        self.auto(scene, assets, cam_angle, dt);
    }
    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, _cam_angle: f32, dt: f32) {
        const SPEED: f32 = 26.0;
        if self.wait > 0.0 {
            self.wait -= dt;
            if self.wait <= 0.0 {
                self.rest.push(self.bugs.displaced());
            }
        } else if self.leg + 1 >= self.path.len() {
            self.pause += dt;
        } else {
            let to = self.path[self.leg + 1];
            let d = [to[0] - self.pos[0], to[1] - self.pos[1]];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if len <= SPEED * dt {
                self.pos = to;
                self.leg += 1;
            } else {
                self.pos = [self.pos[0] + d[0] / len * SPEED * dt, self.pos[1] + d[1] / len * SPEED * dt];
                scene.objects[self.walker].turn = susuki::scene::facing(d);
            }
        }
        let l = self.land;
        let o = &mut scene.objects[self.walker];
        o.pos = self.pos;
        o.alt = l.stand(self.pos[0], self.pos[1]) * self.spacing;
        scene.focus = self.pos;
        let ground = |x: f32, y: f32| l.stand(x, y);
        self.bugs.update(scene, &[self.pos], &ground, self.night, dt);
        if self.wait <= 0.0 && self.pause == 0.0 {
            self.stirred = self.stirred.max(self.bugs.displaced());
        }
        if self.pause > 4.0 && self.rest.len() == 1 {
            self.rest.push(self.bugs.displaced());
        }
    }
    fn done(&self) -> bool {
        self.pause > 4.5
    }
    fn report(&self, cut: bool) -> bool {
        let before = self.rest.first().copied().unwrap_or(f32::NAN);
        let after = self.rest.get(1).copied().unwrap_or(f32::NAN);
        let checks = [
            ("bugs keep to their paths before the walker comes", before < 1.0),
            ("the walker stirs them up", self.stirred > 4.0),
            ("they are back on their paths after it has gone", after < 2.0),
        ];
        let mut ok = true;
        for (what, pass) in checks {
            println!("{} {what}", if pass { "PASS" } else { "FAIL" });
            ok &= pass;
        }
        println!("off their paths: {before:.2} px settled, {:.1} px at most while passing, {after:.2} px after; {} bugs", self.stirred, self.bugs.bugs.len());
        ok || cut
    }
    fn focus(&self) -> [f32; 2] {
        self.pos
    }
}

/// The cavern proof: a cavern shard's rock (cave.rs) as terrain. A walker with a lamp starts on the roof's meadow,
/// goes down the ramp cut in the flank, round to the tunnel in the west cliff, in, and on to the hall under the
/// skylight. While under rock, everything above the walker's head is cut away round them.
fn cave_walk(assets: &Assets, args: &Args) -> Result<Setup, String> {
    use susuki::scene::{Light, Motion, Object};
    let rock = cave::Cave::new(42);
    let tilt = args.tilt.unwrap_or(40.0);
    let spacing = app::tilted(tilt).1;
    let mut objects = Vec::new();
    let mut put = |id: &str, pos: [f32; 2], paint: usize| -> Result<usize, String> {
        let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        objects.push(Object { tall: 1.0, def, paint, pos, turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
        Ok(objects.len() - 1)
    };
    let n = cave::SIZE / cave::CHUNK;
    for cy in 0..n {
        for cx in 0..n {
            let id = format!("cave-{cx}-{cy}");
            if assets.def(&id).is_some() {
                put(&id, [(cx * cave::CHUNK + cave::CHUNK / 2) as f32, (cy * cave::CHUNK + cave::CHUNK / 2) as f32], 0)?;
            }
        }
    }
    // glowing caps on the hall floor
    let caps = [[92.0, 96.0], [124.0, 114.0], [98.0, 122.0], [120.0, 86.0]];
    for (i, c) in caps.iter().enumerate() {
        put("shroom", *c, 1 + i % 2)?;
    }
    let walker = put("swordsman-run", [0.0, 0.0], 0)?;
    let world = [cave::SIZE as f32, cave::SIZE as f32];
    let mut scene = Scene::new(objects, world, None, susuki::effects::Effects::new(&assets.sprites));
    scene.day = Some(0.77);
    // 0: the walker's lamp; 1: the skylight's daylight; then the caps
    scene.lights.push(Light { pos: [0.0, 0.0], radius: 64.0, colour: [1.0, 0.72, 0.42], strength: 1.0 });
    scene.lights.push(Light { pos: cave::SKYLIGHT, radius: 44.0, colour: [0.8, 0.9, 1.0], strength: 1.0 });
    for c in caps {
        scene.lights.push(Light { pos: c, radius: 34.0, colour: [0.45, 0.85, 1.0], strength: 0.9 });
    }
    // the way: roof meadow, ramp head, ramp foot, round to the cliff, into the tunnel, the hall, under the skylight
    let (ry, ty) = (cave::RAMP_Y, cave::TUNNEL_Y);
    let path = vec![
        ([122.0, 62.0], false),
        ([cave::RAMP_X1 + 4.0, ry], false),
        ([cave::RAMP_X0 - 3.0, ry], false),
        ([3.0, ty], false),
        ([18.0, ty], true),
        ([100.0, 106.0], true),
        ([cave::SKYLIGHT[0] - 2.0, cave::SKYLIGHT[1] + 4.0], true),
    ];
    let walk = CaveWalk { rock, path, leg: 0, pos: [0.0; 2], walker, spacing, pause: 0.0, seen: Vec::new(), memory: Vec::new(), in_sight: Vec::new(), sight_key: None, marks: Vec::new(), reach: SIGHT_REACH };
    let mut walk = walk;
    walk.pos = walk.path[0].0;
    walk.place(&mut scene, 0.0, 0.0);
    scene.focus = walk.pos;
    Ok(Setup { play: Some(Box::new(walk)), scale: 3.0, tilt, ..Setup::new(scene) })
}

/// A big cavern (cave::Cave::big, exported by growexport with BIGCAVE=n): in from the west cliff, then hall to hall
/// under each skylight, by the widest way. BIGCAVE (px, default 384) and BIGCAVE_HALLS must match the export.
fn big_cave_walk(assets: &Assets, args: &Args) -> Result<Setup, String> {
    use susuki::scene::{Light, Motion, Object};
    let n: usize = susuki::app::var("BIGCAVE").ok().and_then(|v| v.parse().ok()).unwrap_or(448);
    let halls = susuki::app::var("BIGCAVE_HALLS").ok().and_then(|v| v.parse().ok()).unwrap_or(5);
    let rock = cave::Cave::big(7, n, halls);
    let tilt = args.tilt.unwrap_or(40.0);
    let spacing = app::tilted(tilt).1;
    let mut objects = Vec::new();
    let mut put = |id: &str, pos: [f32; 2], paint: usize, scale: f32| -> Result<usize, String> {
        let def = assets.def(id).ok_or_else(|| format!("no object {id}: run BIGCAVE={n} cargo run --release --example growexport"))?;
        // rock chunks stand as cut; caps and people turn as they like
        let turn = if id.starts_with("bigcave-") { 0.0 } else { (pos[0] * 1.7 + pos[1]) % 6.283 };
        objects.push(Object { tall: 1.0, def, paint, pos, turn, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale });
        Ok(objects.len() - 1)
    };
    let chunks = n.div_ceil(cave::CHUNK);
    for cy in 0..chunks {
        for cx in 0..chunks {
            let id = format!("bigcave-{cx}-{cy}");
            if assets.def(&id).is_some() {
                put(&id, [(cx * cave::CHUNK + cave::CHUNK / 2) as f32, (cy * cave::CHUNK + cave::CHUNK / 2) as f32], 0, 1.0)?;
            }
        }
    }
    // cells one can walk: the hollow (and the open ground outside the rock), kept 3 px off the walls
    let idx = |x: i32, y: i32| y as usize * n + x as usize;
    let open = |x: i32, y: i32| x >= 0 && y >= 0 && x < n as i32 && y < n as i32 && (rock.hollow[idx(x, y)] > 0.0 || rock.top[idx(x, y)] <= 0.0);
    let roomy = |x: i32, y: i32| (-3..=3).all(|dy| (-3..=3).all(|dx| dx * dx + dy * dy > 10 || open(x + dx, y + dy)));
    let walk_ok: Vec<bool> = (0..n * n).map(|i| roomy((i % n) as i32, (i / n) as i32)).collect();
    let bfs = |from: [f32; 2], to: [f32; 2]| -> Vec<[f32; 2]> {
        let snap = |p: [f32; 2]| {
            // the nearest walkable cell
            let (px, py) = (p[0].round() as i32, p[1].round() as i32);
            let mut best = (i32::MAX, px, py);
            for r in 0..12 {
                for dy in -r..=r {
                    for dx in -r..=r {
                        let (x, y) = (px + dx, py + dy);
                        if x >= 0 && y >= 0 && x < n as i32 && y < n as i32 && walk_ok[idx(x, y)] && dx * dx + dy * dy < best.0 {
                            best = (dx * dx + dy * dy, x, y);
                        }
                    }
                }
                if best.0 < i32::MAX {
                    break;
                }
            }
            (best.1, best.2)
        };
        let (s, t) = (snap(from), snap(to));
        let mut prev = vec![u32::MAX; n * n];
        let mut q = std::collections::VecDeque::new();
        prev[idx(s.0, s.1)] = idx(s.0, s.1) as u32;
        q.push_back(s);
        while let Some((x, y)) = q.pop_front() {
            if (x, y) == t {
                break;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (a, b) = (x + dx, y + dy);
                if a >= 0 && b >= 0 && a < n as i32 && b < n as i32 && walk_ok[idx(a, b)] && prev[idx(a, b)] == u32::MAX {
                    prev[idx(a, b)] = idx(x, y) as u32;
                    q.push_back((a, b));
                }
            }
        }
        let mut cells = Vec::new();
        let mut i = idx(t.0, t.1);
        if prev[i] == u32::MAX {
            return vec![to];
        }
        while prev[i] as usize != i {
            cells.push([(i % n) as f32, (i / n) as f32]);
            i = prev[i] as usize;
        }
        cells.reverse();
        // a waypoint every 6 cells, then the corners smoothed
        let mut way: Vec<[f32; 2]> = cells.iter().step_by(6).copied().collect();
        if let Some(l) = cells.last() {
            way.push(*l);
        }
        for _ in 0..2 {
            for k in 1..way.len().saturating_sub(1) {
                let m = [(way[k - 1][0] + way[k + 1][0]) * 0.5, (way[k - 1][1] + way[k + 1][1]) * 0.5];
                let c = [(way[k][0] + m[0]) * 0.5, (way[k][1] + m[1]) * 0.5];
                if walk_ok[idx(c[0].round() as i32, c[1].round() as i32)] {
                    way[k] = c;
                }
            }
        }
        way
    };
    // the way: outside the cliff, in, then to each skylight, nearest first
    let start = [rock.mouth.0[0], rock.mouth.0[1]];
    let mut path = vec![(start, false)];
    let mut marks = Vec::new();
    let mut at = start;
    let mut left: Vec<([f32; 2], f32)> = rock.skylights.clone();
    let mut goals = vec![rock.mouth.1];
    while !left.is_empty() {
        let (k, _) = left.iter().enumerate().min_by(|a, b| {
            let d = |p: [f32; 2]| (p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2);
            d(a.1 .0).total_cmp(&d(b.1 .0))
        }).unwrap();
        let s = left.remove(k);
        at = s.0;
        goals.push(s.0);
    }
    let mut from = start;
    for (g, goal) in goals.iter().enumerate() {
        for p in bfs(from, *goal) {
            path.push((p, true));
        }
        from = path.last().unwrap().0;
        if g > 0 {
            marks.push(path.len() - 1);
        }
    }
    // glowing caps round the hall floors, away from the skylights' light
    let mut caps = Vec::new();
    for (h, m) in rock.halls.iter().enumerate() {
        for k in 0..11 {
            let a = h as f32 * 1.3 + k as f32 * 0.9;
            let r = 8.0 + 4.0 * k as f32;
            let p = [m[0] + a.cos() * r, m[1] + a.sin() * r];
            let (x, y) = (p[0].round() as i32, p[1].round() as i32);
            let lit = rock.skylights.iter().any(|s| (s.0[0] - p[0]).powi(2) + (s.0[1] - p[1]).powi(2) < (s.1 + 4.0).powi(2));
            if x > 2 && y > 2 && x < n as i32 - 2 && y < n as i32 - 2 && rock.covered(p) && !lit && roomy(x, y) {
                caps.push(p);
            }
        }
    }
    for (i, c) in caps.iter().enumerate() {
        put("shroom", *c, 1 + i % 2, if i % 3 == 0 { 0.75 } else { 0.5 })?;
    }
    let walker = put("swordsman-run", [0.0, 0.0], 0, 1.0)?;
    let mut scene = Scene::new(objects, [n as f32, n as f32], None, susuki::effects::Effects::new(&assets.sprites));
    scene.day = Some(susuki::app::var("DAY").ok().and_then(|v| v.parse().ok()).unwrap_or(0.5));
    scene.lights.push(Light { pos: [0.0, 0.0], radius: 64.0, colour: [1.0, 0.72, 0.42], strength: 1.0 });
    for (p, r) in &rock.skylights {
        scene.lights.push(Light { pos: *p, radius: r * 3.0 + 16.0, colour: [1.0, 0.96, 0.82], strength: 1.0 });
    }
    for (i, c) in caps.iter().enumerate() {
        if i % 2 == 0 {
            scene.lights.push(Light { pos: *c, radius: 30.0, colour: [0.45, 0.85, 1.0], strength: 0.85 });
        }
    }
    println!("big cavern {n} px: {} halls, {} skylights, {} caps, way {} waypoints", rock.halls.len(), rock.skylights.len(), caps.len(), path.len());
    let reach = susuki::app::var("SIGHT_REACH").ok().and_then(|v| v.parse().ok()).unwrap_or(130.0);
    let mut walk = CaveWalk { rock, path, leg: 0, pos: start, walker, spacing, pause: 0.0, seen: Vec::new(), memory: Vec::new(), in_sight: Vec::new(), sight_key: None, marks, reach };
    walk.place(&mut scene, 0.0, 0.0);
    scene.focus = walk.pos;
    Ok(Setup { play: Some(Box::new(walk)), scale: 3.0, tilt, ..Setup::new(scene) })
}

/// A small plant's height, times as drawn: seeded by where it stands, 0.75..1.25 (Heph 2026-12-18), so a field of
/// one kind is not all one height. The same place always gives the same plant.
pub fn seeded_tall(p: [f32; 2]) -> f32 {
    let mut h = (p[0].to_bits() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (p[1].to_bits() as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    0.75 + 0.5 * ((h >> 11) as f32 / (1u64 << 53) as f32)
}

/// A real shard from genesis (examples/genesis --export 7, then growexport): its ground in chunks, its trees and
/// plants where the cover says, a few people for scale. No game: the camera stands at the middle (move it with
/// --look X,Y; --size for the whole island).
fn shard_view(assets: &Assets, args: &Args) -> Result<Setup, String> {
    use susuki::scene::{Motion, Object};
    let l = land::Land::load(&susuki::app::var("SHARD").unwrap_or_else(|_| "out/shard-7.bin".into()))?;
    let tilt = args.tilt.unwrap_or(40.0);
    let spacing = app::tilted(tilt).1;
    let world = l.world();
    let mut objects = Vec::new();
    let mut put = |id: &str, pos: [f32; 2], alt: f32, turn: f32, scale: f32| -> Result<(), String> {
        let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        objects.push(Object { tall: 1.0, def, paint: 0, pos, turn, alt, phase: 0.0, motion: Motion::Still, sway: None, flash: 0.0, solid: None, scale });
        Ok(())
    };
    let (cols, rows) = ((world[0] as usize).div_ceil(land::CHUNK), (world[1] as usize).div_ceil(land::CHUNK));
    for cy in 0..rows {
        for cx in 0..cols {
            let id = format!("shard-{cx}-{cy}");
            if assets.def(&id).is_some() {
                let c = land::CHUNK as f32;
                put(&id, [cx as f32 * c + c * 0.5, cy as f32 * c + c * 0.5], 0.0, 0.0, 1.0)?;
            }
        }
    }
    let years = susuki::app::var("ECO_YEARS").ok().and_then(|y| y.parse().ok()).unwrap_or(80);
    let eco = ecology::grow(&l, years);
    let mut kinds = std::collections::BTreeMap::new();
    for (i, t) in eco.trees.iter().enumerate().filter(|(_, t)| t.height > 0.15) {
        let mut o_scale = 0.35 + 0.65 * t.height;
        o_scale = (o_scale * 8.0).round() / 8.0;
        let id = ecology::TREES[t.kind].id;
        *kinds.entry(id).or_insert(0) += 1;
        put(id, t.pos, l.stand(t.pos[0], t.pos[1]) * spacing, (i as f32 * 2.399) % 6.283, o_scale)?;
    }
    println!("ecology {years} years: {} trees ({} took, {} died): {kinds:?}; {} small plants, {} grass tufts", eco.trees.len(), eco.born, eco.died, eco.herbs.len(), eco.sward.len());
    // people for scale, round the middle
    let mid = [world[0] * 0.5, world[1] * 0.5];
    for k in 0..5 {
        let p = [mid[0] - 60.0 + k as f32 * 30.0, mid[1] + (k % 2) as f32 * 20.0];
        if l.top(p[0], p[1]) > 0.0 {
            put("swordsman-idle", p, l.stand(p[0], p[1]) * spacing, 0.0, 1.0)?;
        }
    }
    for (i, (id, p)) in eco.herbs.iter().enumerate() {
        if l.stream(p[0], p[1]) || l.water(p[0], p[1]).is_some() {
            continue;
        }
        let def = assets.def(id).ok_or_else(|| format!("no object {id}: run cargo run --release --example growexport"))?;
        objects.push(Object { tall: seeded_tall(*p), def, paint: 0, pos: *p, turn: (i as f32 * 2.399) % 6.283, alt: l.stand(p[0], p[1]) * spacing, phase: 0.0, motion: Motion::Still, sway: None, flash: 0.0, solid: None, scale: 1.0 });
    }
    if let Some(def) = assets.def("tuft") {
        for (paint, p, turn, scale) in &eco.sward {
            if l.stream(p[0], p[1]) || l.water(p[0], p[1]).is_some() {
                continue;
            }
            objects.push(Object { tall: seeded_tall(*p), def, paint: *paint, pos: *p, turn: *turn, alt: l.stand(p[0], p[1]) * spacing, phase: 0.0, motion: Motion::Still, sway: None, flash: 0.0, solid: None, scale: *scale });
        }
    }
    // what the land grows by itself: stones along the streams and under the risers, lily pads and reeds at ponds
    if assets.def("grown-boulder-0").is_some() {
        for (i, (p, size, mossy)) in l.rocks().iter().enumerate() {
            let scale = ((size * 8.0).round() / 8.0).max(0.25);
            let def = assets.def(&format!("grown-{}-{}", if *mossy { "mossrock" } else { "boulder" }, i % 3)).unwrap();
            objects.push(Object { tall: 1.0, def, paint: 0, pos: *p, turn: (i as f32 * 2.399) % 6.283, alt: l.stand(p[0], p[1]) * spacing, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale });
        }
    }
    let (pads, reeds) = l.pond_life();
    if let Some(def) = assets.def("fx-lily") {
        for (i, (p, w, paint)) in pads.iter().enumerate() {
            objects.push(Object { tall: 1.0, def, paint: *paint as usize, pos: *p, turn: (i as f32 * 2.399) % 6.283, alt: (w.floor() + 0.5) * spacing, phase: 0.0, motion: Motion::Still, sway: Some(0.0), flash: 0.0, solid: None, scale: 1.0 });
        }
    }
    if let Some(def) = assets.def("grass") {
        for (i, p) in reeds.iter().enumerate() {
            if l.top(p[0], p[1]) > 0.0 && l.water(p[0], p[1]).is_none() {
                objects.push(Object { tall: seeded_tall(*p), def, paint: 2 * (i % 3 == 0) as usize, pos: *p, turn: (i as f32 * 2.399) % 6.283, alt: l.stand(p[0], p[1]) * spacing, phase: 0.0, motion: Motion::Still, sway: None, flash: 0.0, solid: None, scale: 1.25 });
            }
        }
    }
    println!("falls at {:?}", l.falls(4.0));
    println!("shard {}: {:.0} x {:.0} px, balance {:?}; {} falls, {} lily pads, {} reeds", l.seed, world[0], world[1], l.balance, l.falls(4.0).len(), pads.len(), reeds.len());
    let mut scene = Scene::new(objects, world, None, susuki::effects::Effects::new(&assets.sprites));
    scene.terrain = Some(l.terrain(&assets.ramps, Some(&eco.floor_light)));
    scene.day = Some(susuki::app::var("DAY").ok().and_then(|v| v.parse().ok()).unwrap_or(0.42));
    scene.focus = mid;
    Ok(Setup { scale: 2.0, tilt, ..Setup::new(scene) })
}

/// The shard's forest growing year by year (ecology.rs), for filming: `--bench --scene timelapse --video FILE`. The
/// ground is exported open (ECO_YEARS=0 growexport) since its cover cannot change while the engine runs. TL_YEARS
/// years at TL_FRAMES frames a year; the camera turns slowly round the middle.
fn timelapse(assets: &Assets, args: &Args) -> Result<Setup, String> {
    use susuki::scene::{Motion, Object};
    let land: &'static land::Land = Box::leak(Box::new(land::Land::load(&susuki::app::var("SHARD").unwrap_or_else(|_| "out/shard-7.bin".into()))?));
    let tilt = args.tilt.unwrap_or(40.0);
    let spacing = app::tilted(tilt).1;
    let world = land.world();
    let mut objects = Vec::new();
    let (cols, rows) = ((world[0] as usize).div_ceil(land::CHUNK), (world[1] as usize).div_ceil(land::CHUNK));
    for cy in 0..rows {
        for cx in 0..cols {
            if let Some(def) = assets.def(&format!("shard-{cx}-{cy}")) {
                let c = land::CHUNK as f32;
                objects.push(Object { tall: 1.0, def, paint: 0, pos: [cx as f32 * c + c * 0.5, cy as f32 * c + c * 0.5], turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: None, flash: 0.0, solid: None, scale: 1.0 });
            }
        }
    }
    let ground = objects.len();
    let mut scene = Scene::new(objects, world, None, susuki::effects::Effects::new(&assets.sprites));
    scene.terrain = Some(land.terrain(&assets.ramps, None));
    scene.day = Some(susuki::app::var("DAY").ok().and_then(|v| v.parse().ok()).unwrap_or(0.6));
    scene.focus = [world[0] * 0.5, world[1] * 0.5];
    let env = |k: &str, d: u32| susuki::app::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let mut tl = Timelapse { forest: ecology::Forest::new(land), land, ground, spacing, frame: 0, per_year: env("TL_FRAMES", 5), years: env("TL_YEARS", 500), turn: susuki::app::var("TL_TURN").ok().and_then(|v| v.parse().ok()).unwrap_or(0.012), centre: scene.focus };
    tl.plant(&mut scene, assets);
    Ok(Setup { play: Some(Box::new(tl)), scale: 1.0, tilt, ..Setup::new(scene) })
}

struct Timelapse {
    forest: ecology::Forest<'static>,
    land: &'static land::Land,
    ground: usize,
    spacing: f32,
    frame: u32,
    per_year: u32,
    years: u32,
    /// Radians a second the camera turns.
    turn: f32,
    centre: [f32; 2],
}

impl Timelapse {
    /// The scene's plants as the forest stands now: trees by height, then the herbs.
    fn plant(&self, scene: &mut Scene, assets: &Assets) {
        use susuki::scene::{Motion, Object};
        scene.objects.truncate(self.ground);
        let l = self.land;
        for t in self.forest.trees.iter().filter(|t| t.height > 0.1) {
            let Some(def) = assets.def(ecology::TREES[t.kind].id) else { continue };
            let scale = ((0.35 + 0.65 * t.height) * 8.0).round() / 8.0;
            scene.objects.push(Object { tall: 1.0, def, paint: 0, pos: t.pos, turn: (t.id as f32 * 2.399) % 6.283, alt: l.stand(t.pos[0], t.pos[1]) * self.spacing, phase: 0.0, motion: Motion::Still, sway: None, flash: 0.0, solid: None, scale });
        }
        if let Some(def) = assets.def("tuft") {
            for (paint, p, turn, scale) in self.forest.sward() {
                scene.objects.push(Object { tall: seeded_tall(p), def, paint, pos: p, turn, alt: l.stand(p[0], p[1]) * self.spacing, phase: 0.0, motion: Motion::Still, sway: None, flash: 0.0, solid: None, scale });
            }
        }
        for (i, (id, p)) in self.forest.herbs().into_iter().enumerate() {
            let Some(def) = assets.def(id) else { continue };
            scene.objects.push(Object { tall: seeded_tall(p), def, paint: 0, pos: p, turn: ((p[0] * 7.0 + p[1] * 13.0 + i as f32 * 0.0) * 2.399) % 6.283, alt: l.stand(p[0], p[1]) * self.spacing, phase: 0.0, motion: Motion::Still, sway: None, flash: 0.0, solid: None, scale: 1.0 });
        }
        scene.regrid();
    }
}

impl Play for Timelapse {
    fn update(&mut self, scene: &mut Scene, assets: &Assets, _keys: &Keys, cam_angle: f32, dt: f32) {
        self.auto(scene, assets, cam_angle, dt);
    }
    fn auto(&mut self, scene: &mut Scene, assets: &Assets, _cam_angle: f32, _dt: f32) {
        self.frame += 1;
        if self.frame % self.per_year == 0 && self.forest.year < self.years {
            self.forest.step();
            self.plant(scene, assets);
        }
    }
    fn done(&self) -> bool {
        self.forest.year >= self.years && self.frame > (self.years + 40) * self.per_year
    }
    fn report(&self, _cut: bool) -> bool {
        println!("timelapse: {} years, {} trees standing ({} took, {} died)", self.forest.year, self.forest.trees.len(), self.forest.born, self.forest.died);
        self.forest.debug();
        true
    }
    fn focus(&self) -> [f32; 2] {
        self.centre
    }
    fn camera(&self) -> Option<([f32; 2], f32)> {
        Some((self.centre, self.frame as f32 / 60.0 * self.turn))
    }
}

struct CaveWalk {
    rock: cave::Cave,
    path: Vec<([f32; 2], bool)>,
    leg: usize,
    pos: [f32; 2],
    walker: usize,
    spacing: f32,
    pause: f32,
    /// (what, the walker's height in slices, cut on) at each waypoint reached
    seen: Vec<(usize, f32, bool)>,
    /// Every cell of the cave ever in sight (cave::Cave::sight), and how many were in sight at each waypoint.
    memory: Vec<bool>,
    in_sight: Vec<(usize, usize)>,
    sight_key: Option<(i32, i32, i32)>,
    /// Big caves: the waypoints under the skylights (empty: the small cave's checks), and how far sight floods.
    marks: Vec<usize>,
    reach: f32,
}

const CAVE_SPEED: f32 = 40.0;
/// Slices above the walker's feet the cutaway leaves standing: the walls round them, not the roof.
#[allow(dead_code)]
const CUT_ABOVE: f32 = 22.0;
/// How far the hollow one stands in is followed, in px.
const SIGHT_REACH: f32 = 90.0;
/// Seconds the world outside takes to go dark as one steps under the rock.
const SIGHT_FADE: f32 = 0.6;

impl CaveWalk {
    fn under(&self) -> bool {
        self.path[self.leg].1
    }
    fn place(&mut self, scene: &mut Scene, cam_angle: f32, dt: f32) {
        let under = self.under();
        let h = self.rock.ground(self.pos, under);
        let o = &mut scene.objects[self.walker];
        o.pos = self.pos;
        o.alt = h * self.spacing;
        // the see-through round a body measures from the ground: only on the ground (or a cave's floor) is it right
        scene.pushers.clear();
        if h < 1.0 {
            scene.pushers.push(susuki::scene::Pusher { pos: self.pos, radius: 12.0, strength: 0.0 });
        }
        scene.lights[0].pos = self.pos;
        // under rock only the hollow one stands in is drawn (the light still sees all of it)
        scene.cut = None;
        // inside means under the rock: in a skylight's shaft or out on open ground the whole world is drawn, but
        // what was seen is still remembered
        let inside = susuki::app::var("NO_SIGHT").is_err() && under && self.rock.in_cavern(self.pos);
        // worked out again only when the walker steps into another cell (or the camera turns): what is in sight
        // does not flutter as they move within one
        let key = (self.pos[0].round() as i32, self.pos[1].round() as i32, (cam_angle * 16.0).round() as i32);
        if susuki::app::var("SIGHT_TRACE").is_ok() && inside != scene.sight.is_some() {
            println!("leg {} at {:?}: inside {inside}", self.leg, self.pos);
        }
        // under rock the lamps shine by day as by night, coming on as the eyes get used to the dark
        scene.lamps_by_day = if inside { (scene.lamps_by_day + dt / SIGHT_FADE).min(1.0) } else { (scene.lamps_by_day - dt / SIGHT_FADE).max(0.0) };
        if !inside {
            scene.sight = None;
            self.sight_key = None;
        } else {
            let fade = match &scene.sight { Some(s) => (s.fade - dt / SIGHT_FADE).max(0.0), None => 1.0 };
            if self.sight_key != Some(key) || scene.sight.is_none() {
                self.sight_key = Some(key);
                let toward = [cam_angle.sin(), cam_angle.cos()];
                scene.sight = Some(self.rock.sight(self.pos, toward, self.reach, app::SIGHT_KNEE as u8, &mut self.memory));
            }
            if let Some(s) = &mut scene.sight {
                s.fade = fade;
            }
        }
        if let (Some(s), Ok(path), true) = (&scene.sight, susuki::app::var("SIGHT_DUMP"), self.leg == susuki::app::var("SIGHT_LEG").ok().and_then(|v| v.parse().ok()).unwrap_or(4)) {
            let px: Vec<u8> = s.cells.iter().flat_map(|c| match c[1] { 1 => [c[0], 200, 60, 255], 2 => [40, 40, 120, 255], _ => [0, 0, 0, 255] }).collect();
            let _ = susuki::render::write_png(std::path::Path::new(&path), &px, s.cols, s.rows);
            println!("sight dumped; camera angle {cam_angle}");
        }
    }
}

impl Play for CaveWalk {
    fn update(&mut self, scene: &mut Scene, assets: &Assets, _keys: &Keys, cam_angle: f32, dt: f32) {
        self.auto(scene, assets, cam_angle, dt);
    }
    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, cam_angle: f32, dt: f32) {
        if self.leg + 1 >= self.path.len() {
            self.pause += dt;
        } else {
            let to = self.path[self.leg + 1].0;
            let d = [to[0] - self.pos[0], to[1] - self.pos[1]];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
            let step = CAVE_SPEED * dt;
            if len <= step {
                self.pos = to;
                self.leg += 1;
                let h = self.rock.ground(self.pos, self.under());
                self.seen.push((self.leg, h, self.under()));
            } else {
                self.pos = [self.pos[0] + d[0] / len * step, self.pos[1] + d[1] / len * step];
                scene.objects[self.walker].turn = susuki::scene::facing(d);
            }
        }
        self.place(scene, cam_angle, dt);
        if let (Some(s), Some(last)) = (&scene.sight, self.seen.last()) {
            if !self.in_sight.iter().any(|v| v.0 == last.0) {
                self.in_sight.push((last.0, s.cells.iter().filter(|c| c[1] == 1).count()));
            }
        }
    }
    fn done(&self) -> bool {
        self.pause > 1.5
    }
    fn report(&self, cut: bool) -> bool {
        let at = |leg: usize| self.seen.iter().find(|s| s.0 == leg);
        if !self.marks.is_empty() {
            let cells = self.rock.n * self.rock.n;
            let inside: Vec<_> = self.in_sight.iter().filter(|v| v.1 > 0).collect();
            let checks = [
                ("walked in from outside the cliff", !self.rock.in_cavern(self.path[0].0)),
                ("stood in every skylight's sunbeam", self.marks.iter().all(|&m| at(m).is_some() && { let p = self.path[m].0; let i = p[1].round() as usize * self.rock.n + p[0].round() as usize; self.rock.sky[i] })),
                ("the way never passes through rock", self.path.iter().all(|(p, _)| { let i = p[1].round() as usize * self.rock.n + p[0].round() as usize; self.rock.hollow[i] > 0.0 || self.rock.top[i] <= 0.0 })),
                ("in the halls only part of the cave is in sight", !inside.is_empty() && inside.iter().all(|v| v.1 < cells / 4)),
                ("much of the cave seen by the end", self.memory.iter().filter(|&&m| m).count() > self.rock.hall_cells / 2),
            ];
            let mut ok = true;
            for (what, pass) in checks {
                println!("{} {what}", if pass { "PASS" } else { "FAIL" });
                ok &= pass;
            }
            let most = inside.iter().map(|v| v.1).max().unwrap_or(0);
            println!("hall {} cells; {} remembered; most in sight at once {most}; leg {} of {} waypoints at {:?}; marks {:?}", self.rock.hall_cells, self.memory.iter().filter(|&&m| m).count(), self.leg, self.path.len(), self.pos, self.marks);
            return ok || cut;
        }
        let start = self.rock.ground(self.path[0].0, false);
        let checks = [
            ("starts on the roof's meadow (height > 40)", start > 40.0),
            ("ramp foot is the ground (0)", at(2).is_some_and(|s| s.1 == 0.0)),
            ("in the tunnel the roof is cut away", at(4).is_some_and(|s| s.2)),
            ("in the hall only part of the cave is in sight", self.in_sight.iter().any(|v| v.0 >= 5 && v.1 > 200 && v.1 < cave::SIZE * cave::SIZE / 3)),
            ("under the skylight, on the hall floor with the cut on", at(6).is_some_and(|s| s.1 == 0.0 && s.2)),
        ];
        let mut ok = true;
        for (what, pass) in checks {
            println!("{} {what}", if pass { "PASS" } else { "FAIL" });
            ok &= pass;
        }
        println!("roof top at start {start:.0} slices; hall {} cells; cells in sight at waypoints {:?}", self.rock.hall_cells, self.in_sight);
        ok || cut
    }
    fn focus(&self) -> [f32; 2] {
        self.pos
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let help = format!("{HELP}{}", app::OPTIONS);
    app::set_lighting(include_str!("ground.wgsl"));
    app::main_in("examples/novum/assets", "novum", &help, &|_| true, &make);
}

/// In a browser nothing starts by itself: the page downloads a pack of the assets one scene needs
/// (tools/novum-web-assets.py cuts it) and calls `novum_start` with it and its choices as one line,
/// `scene=meadow&MEADOW_CAST=monk`: names in capitals are settings (what the desktop reads from the environment),
/// the rest are arguments.
#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn novum_start(pack: Vec<u8>, line: String) {
    let (mut vars, mut args) = (Vec::new(), Vec::new());
    for pair in line.split('&').filter(|p| !p.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if key.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit()) {
            vars.push((key.to_string(), value.to_string()));
        } else {
            args.push(pair);
        }
    }
    app::set_vars(vars);
    app::set_lighting(include_str!("ground.wgsl"));
    app::web_with("examples/novum/assets", "novum", &pack, &make, &args.join("&"));
}

/// The page's joypad and buttons (see `app::touch`), called whenever either changes.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn novum_pad(x: f32, y: f32, pressed: u32) {
    app::touch([x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0)], pressed);
}
