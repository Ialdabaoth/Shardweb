//! nOvum's first-hour walkthrough, cut down: a town square with a guild dojo, a portal under the torii, a shard
//! where monsters and their boss wait, and the boss redeemed rather than slain. Then the waystone takes you home.
//!
//! `Quest` watches the `Game` after every frame and moves the story on: it does not touch the fight itself. The
//! fighters, cuts, guards and skills are all `game.rs`. `Guide` is the stand-in player that walks it under `--bench`,
//! and the `Quest` keeps the frame of every step it saw, for the PASS/FAIL report.

use crate::game::{Auto, Brain, Fighter, Game, State, BANDIT};
use susuki::assets::Assets;
use susuki::scene::{Light, Scene};

type V = [f32; 2];

fn dist(a: V, b: V) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// The shard's boss: a bandit chief, four times as hard to fell, who cannot be staggered as often.
pub const CHIEF: Fighter = Fighter { health: 240.0, damage: 14.0, poise: 2.2, run: 52.0, ..BANDIT };
/// Seconds the boss lies still before it rises, redeemed.
const RISE_SECS: f32 = 1.6;
/// Seconds after the redemption before the waystone takes the player home.
const HOME_SECS: f32 = 3.0;
/// Px from the tutor at which the player is taken into the guild.
const TUTOR_REACH: f32 = 30.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    /// In the square: walk to the dojo.
    ToDojo,
    /// A Fighter now: the portal under the torii is open.
    ToPortal,
    /// In the shard, fighting.
    Shard,
    /// The boss has fallen and is about to rise.
    Falling,
    /// The boss stands, redeemed; the waystone is warming.
    Redeemed,
    /// Home, with the redeemed boss.
    Home,
}

/// Where the walkthrough's places are, in the world.
pub struct Places {
    pub square: V,
    pub tutor: V,
    pub gate: V,
    pub arrive: V,
    pub minions: Vec<V>,
    pub boss: V,
}

impl Places {
    /// Places in the field's world (field.rs): the shrine yard is the town square and the shrine the dojo; the
    /// torii south of it is the portal; the shard is the stretch of path far to the south.
    pub fn in_field(scene: &Scene) -> Places {
        let m = scene.meadow.as_ref().expect("the field has a meadow");
        let yard = m.yard;
        let on_path = |y: f32| [m.path_x(y), y];
        Places {
            square: [yard[0], yard[1] + 45.0],
            tutor: [yard[0], yard[1] - 38.0],
            gate: [yard[0], yard[1] + m.yard_r + 120.0],
            arrive: on_path(1960.0),
            minions: vec![
                [on_path(1830.0)[0] - 30.0, 1830.0],
                [on_path(1810.0)[0] + 34.0, 1810.0],
                [on_path(1760.0)[0] + 4.0, 1760.0],
            ],
            boss: on_path(1660.0),
        }
    }
}

pub struct Quest {
    pub step: Step,
    pub places: Places,
    pub tutor: usize,
    pub minions: Vec<usize>,
    pub boss: usize,
    /// Seconds in the current step.
    pub step_time: f32,
    /// Frames counted, and the frame each step began.
    pub frames: usize,
    pub log: Vec<(usize, Step)>,
    /// A line said to the player, and seconds it has been up.
    pub said: Option<(&'static str, &'static str, f32)>,
    /// Seconds since the portal or the waystone moved the player: the HUD flashes white.
    pub flash: f32,
    /// The redeemed boss was moved home beside the player.
    pub boss_home: bool,
    /// Index into `Scene::lights` of the portal's light.
    portal_light: usize,
}

impl Quest {
    /// Puts the cast in place: the player in the square, the tutor at the dojo door, the minions and the boss in
    /// the shard. Call it once, after `Game::field` with no bandits.
    pub fn new(game: &mut Game, assets: &Assets, scene: &mut Scene) -> Result<Quest, String> {
        let places = Places::in_field(scene);
        let p = game.player;
        game.actors[p].pos = places.square;
        game.actors[p].facing = [0.0, -1.0];
        // the tutor spirit: a swordsman in the other colours, on the player's side, who stands and teaches
        let tutor = game.spawn(assets, scene, &crate::game::SWORDSMAN, places.tutor, 0, None)?;
        game.actors[tutor].facing = [0.0, 1.0];
        paint(game, scene, tutor, 1);
        let mut minions = Vec::new();
        for (n, at) in places.minions.iter().enumerate() {
            let i = game.spawn(assets, scene, &BANDIT, *at, 1, Some(Brain::new(150.0, 0.9 + n as f32 * 0.2)))?;
            game.actors[i].facing = [0.0, 1.0];
            minions.push(i);
        }
        let boss = game.spawn(assets, scene, &CHIEF, places.boss, 1, Some(Brain::new(130.0, 1.1)))?;
        game.actors[boss].facing = [0.0, 1.0];
        paint(game, scene, boss, 1);
        // late morning: the bright 16-bit palette reads best in daylight (the day still turns, six minutes long)
        scene.day = Some(0.42);
        // the portal glows faintly while it sleeps, and brightly once the player may use it
        scene.lights.push(Light { pos: places.gate, radius: 60.0, colour: [0.55, 0.65, 1.0], strength: 0.2 });
        let portal_light = scene.lights.len() - 1;
        Ok(Quest {
            step: Step::ToDojo,
            places,
            tutor,
            minions,
            boss,
            step_time: 0.0,
            frames: 0,
            log: vec![(0, Step::ToDojo)],
            said: Some(("Town crier", "Welcome to the square! The dojo is just north.", 0.0)),
            flash: 9.0,
            boss_home: false,
            portal_light,
        })
    }

    fn go(&mut self, step: Step) {
        self.step = step;
        self.step_time = 0.0;
        self.log.push((self.frames, step));
    }

    fn say(&mut self, who: &'static str, line: &'static str) {
        self.said = Some((who, line, 0.0));
    }

    /// What to do now, for the HUD.
    pub fn goal(&self) -> &'static str {
        match self.step {
            Step::ToDojo => "Visit the Fighters' dojo",
            Step::ToPortal => "Step through the portal",
            Step::Shard => "Reclaim the shard",
            Step::Falling | Step::Redeemed => "The shard is reclaimed",
            Step::Home => "Home again",
        }
    }

    /// The shard's foes still standing, and how many there were.
    pub fn foes(&self, game: &Game) -> (usize, usize) {
        let all = self.minions.iter().chain(std::iter::once(&self.boss));
        let left = all.filter(|&&i| game.actors[i].alive() && game.actors[i].team != 0).count();
        (left, self.minions.len() + 1)
    }

    pub fn in_shard(&self) -> bool {
        matches!(self.step, Step::Shard | Step::Falling | Step::Redeemed)
    }

    /// Moves the story on after a frame of the game.
    pub fn after(&mut self, game: &mut Game, scene: &mut Scene, dt: f32) {
        self.frames += 1;
        self.step_time += dt;
        self.flash += dt;
        if let Some(s) = &mut self.said {
            s.2 += dt;
            if s.2 > 5.0 {
                self.said = None;
            }
        }
        let p = game.player;
        if !game.actors[p].alive() {
            return;
        }
        let at = game.actors[p].pos;
        match self.step {
            Step::ToDojo => {
                // the portal sleeps: until the player has a guild, the path south of the square is closed
                let wall = self.places.gate[1] - 26.0;
                if at[1] > wall {
                    game.actors[p].pos[1] = wall;
                    game.actors[p].vel[1] = game.actors[p].vel[1].min(0.0);
                    if self.said.is_none_or(|s| s.2 > 2.0) {
                        self.say("Portal", "It sleeps. Join a guild at the dojo first.");
                    }
                }
                if dist(at, self.places.tutor) < TUTOR_REACH {
                    self.say("Tutor spirit", "Welcome, Fighter! The portal south will wake for you.");
                    scene.lights[self.portal_light].strength = 1.0;
                    scene.lights[self.portal_light].radius = 90.0;
                    self.go(Step::ToPortal);
                }
            }
            Step::ToPortal => {
                let g = self.places.gate;
                if (at[0] - g[0]).abs() < 22.0 && (at[1] - g[1]).abs() < 12.0 {
                    teleport(game, p, self.places.arrive);
                    self.flash = 0.0;
                    self.say("Shard", "Monsters hold this shard. Fell them, then redeem their chief.");
                    self.go(Step::Shard);
                }
            }
            Step::Shard => {
                if game.actors[self.boss].state == State::Dead {
                    self.say("Chief", "...I yield. Let me make it right.");
                    self.go(Step::Falling);
                }
            }
            Step::Falling => {
                if self.step_time > RISE_SECS {
                    // redeemed, not slain: the chief rises on the player's side, healed, its brain gone quiet
                    let b = &mut game.actors[self.boss];
                    b.state = State::Idle;
                    b.state_time = 0.0;
                    b.team = 0;
                    b.brain = None;
                    b.health = b.kind.health * 0.5;
                    b.flash = 1.0;
                    paint(game, scene, self.boss, 0);
                    self.say("Waystone", "Shard reclaimed! Your waystone hums: home soon.");
                    self.go(Step::Redeemed);
                }
            }
            Step::Redeemed => {
                // the waystone waits for the last minion, if one is still up
                let minions_up = self.minions.iter().any(|&i| game.actors[i].alive());
                if self.step_time > HOME_SECS && !minions_up {
                    teleport(game, p, self.places.square);
                    let beside = [self.places.square[0] + 24.0, self.places.square[1]];
                    teleport(game, self.boss, beside);
                    game.actors[self.boss].facing = [-1.0, 0.0];
                    self.boss_home = dist(game.actors[self.boss].pos, beside) < 8.0;
                    self.flash = 0.0;
                    self.say("Chief", "So this is your town. I'll guard the square.");
                    self.go(Step::Home);
                }
            }
            Step::Home => {}
        }
    }
}

fn teleport(game: &mut Game, i: usize, to: V) {
    let r = game.actors[i].kind.radius;
    let a = &mut game.actors[i];
    a.pos = game.world.push_out(to, r, [0.0, 30.0]);
    a.vel = [0.0, 0.0];
}

fn paint(game: &Game, scene: &mut Scene, i: usize, paint: usize) {
    if let Some((index, _, _)) = game.actors[i].body {
        if let Some(o) = scene.objects.get_mut(index) {
            o.paint = paint;
        }
    }
}

/// Plays the walkthrough with nobody at the keys: walks to the tutor, then the portal, then fights its way to the
/// boss. The fighting is `game::Auto`'s; this only hands it one stop at a time.
pub struct Guide {
    auto: Auto,
    leg: Option<Step>,
    /// Frames since the walkthrough ended, or the player fell.
    after: usize,
    pub frames: usize,
}

impl Guide {
    pub fn new() -> Guide {
        Guide { auto: Auto::new(Vec::new()), leg: None, after: 0, frames: 0 }
    }

    pub fn done(&self) -> bool {
        self.after > 150
    }

    pub fn frame(&mut self, game: &mut Game, quest: &Quest, scene: &mut Scene, cam_angle: f32, dt: f32) {
        self.frames += 1;
        if self.leg != Some(quest.step) {
            self.leg = Some(quest.step);
            let pl = &quest.places;
            let route = match quest.step {
                Step::ToDojo => vec![[pl.tutor[0], pl.tutor[1] + 20.0]],
                Step::ToPortal => vec![[pl.gate[0], pl.gate[1] - 60.0], [pl.gate[0], pl.gate[1] + 2.0]],
                Step::Shard => vec![[pl.boss[0], pl.boss[1] + 30.0], pl.boss],
                _ => Vec::new(),
            };
            self.auto = Auto::new(route);
        }
        self.auto.frame(game, scene, cam_angle, dt);
        if quest.step == Step::Home || !game.actors[game.player].alive() {
            self.after += 1;
        }
    }
}

/// The report under `--bench`: a line for each step of the walkthrough, PASS or FAIL.
pub fn report(quest: &Quest, game: &Game, cut: bool) -> bool {
    let reached = |s: Step| quest.log.iter().find(|(_, t)| *t == s).map(|(f, _)| *f);
    for (frame, step) in &quest.log {
        println!("frame {frame}: {step:?}");
    }
    let p = &game.actors[game.player];
    let b = &game.actors[quest.boss];
    let checks: [(&str, bool, String); 6] = [
        ("the player joins the Fighters at the dojo", reached(Step::ToPortal).is_some(), format!("frame {:?}", reached(Step::ToPortal))),
        ("the portal takes the player to the shard", reached(Step::Shard).is_some(), format!("frame {:?}", reached(Step::Shard))),
        (
            "every minion in the shard falls",
            quest.minions.iter().all(|&i| !game.actors[i].alive()),
            format!("{} of {} down", quest.minions.iter().filter(|&&i| !game.actors[i].alive()).count(), quest.minions.len()),
        ),
        (
            "the boss falls and rises redeemed, on the player's side",
            reached(Step::Redeemed).is_some() && b.alive() && b.team == 0,
            format!("state {:?}, team {}, health {:.0} of {:.0}", b.state, b.team, b.health, b.kind.health),
        ),
        ("the waystone takes the player home with the boss", reached(Step::Home).is_some() && quest.boss_home, format!("frame {:?}, boss beside the player: {}", reached(Step::Home), quest.boss_home)),
        ("the player lives through it", p.alive(), format!("health {:.0} of {:.0}", p.health, p.kind.health)),
    ];
    let mut ok = true;
    for (name, pass, detail) in &checks {
        println!("{}  {name}: {detail}", if *pass { "PASS" } else { "FAIL" });
        ok &= pass;
    }
    if cut && !ok {
        println!("note: stopped by --frames before the walkthrough ended");
        return true;
    }
    ok
}
