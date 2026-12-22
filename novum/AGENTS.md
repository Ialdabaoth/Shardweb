# Susuki, for coding agents

Susuki is a pixel-art game engine in Rust, drawing sprite stacks with WebGPU (`wgpu`). Art, levels and games are code
and text files: there is no editor. Every run can be checked without a window. `README.md` has the details and the
measurements; "Not done yet" there lists the known limits.

## Commands

Run from the repository root. Drawing needs a GPU; `cargo test` does not.

```
cargo test --release                                                    # unit and save tests
cargo run --release --example field -- --bench --scene fight-test       # scripted fight: PASS/FAIL lines, exit code 1 on a failure
cargo run --release --example field -- --bench                          # a stand-in player plays the whole field; prints hits, stops and timings
cargo run --release -- --compare                                        # draws every object and counts pixels that differ from its reference picture
cargo run --release --example field -- --help                           # every flag
cargo run --release --example lamplighter -- --bench                    # a stand-in player wins the quiet game: PASS/FAIL. With --scene late it loses
cargo run --release --example rainstrike -- --bench                     # pictures of its districts and a scripted fight, in out/rainstrike-preview/
cargo run --release --example viraj -- --bench                          # the rally's autopilot drives all ten stages: PASS/FAIL, exit code 1 on a failure
cargo test --release --example viraj                                    # a game's own tests; also with lamplighter and rainstrike. The rally's take 90 seconds
```

## See, hear and test a change

**Use `--bench`: it opens no window.** Without it a game opens one on the user's screen and waits for keys.

```
# frame 342 as a PNG, every pixel 2 x 2
cargo run --release --example field -- --bench --size 640x360 --frames 342 --shot out/shot.png --shot-scale 2
# what would be heard, as a WAV
cargo run --release --example field -- --bench --frames 600 --wav out/run.wav
# a clip (needs ffmpeg; lossless and large, about 45 MB a second at this size: shrink it before sharing)
cargo run --release --example field -- --bench --size 322x182 --frames 300 --video out/run.mkv --shot-scale 4
```

- Write pictures and recordings to `out/`, which git ignores, and open the PNG: a change that compiles can still look wrong.
- Frames are 1/60 s. The same flags give the same run, so a frame number from one report can be used in the next.
- These flags belong to the engine's `app` module, which the field and Lamplighter use. Rainstrike and the rally have their
  own `main` and know only what is listed in their READMEs; the rally's `--bench` also takes `--stage N` and `--wav FILE`.
- `--bench` stops after 3000 frames (50 seconds) unless `--frames N` says otherwise, and `--frames` does not stop when
  the game is done. It presses nothing in menus and ignores `Ask::Restart`: test those with unit tests that call
  `Play::ui` with a `UiInput`. For an ending that comes later, add a scene that starts near it.
- `--day T`, `--rain X`, `--fog X`, `--look X,Y`, `--turn DEG` and `--ui NAME` set up what a picture should show.

## Where things are

| Path | What |
| --- | --- |
| `src/` | The engine, a library. `src/lib.rs` lists the modules. It knows no game: game rules do not go here |
| `src/app.rs` | The `Play` trait a game implements, `Setup`, the flags, the window and `--bench` |
| `src/shaders/` | WGSL. `slices` draws objects, `light` does light, ground and shadows |
| `examples/field/` | Starter game: a fight in a windy field. Runs from a fresh clone |
| `examples/lamplighter/` | Starter game without fighting, under 900 lines: walk, light lanterns, a timer, title, pause, won and lost screens, objects of its own |
| `examples/rainstrike/` | Starter game: a brawler in a harbor, with its own camera and ground shader |
| `examples/viraj/` | Starter game: Aegean Rally. Driving physics, rivals, its own light shader. About 240 MB of art and music; README.md says how to clone without it |
| `levels/field.json` | The field's level: objects, lights, wind, marks, walls |
| `art/*.html` | Objects drawn as code. `assets/` is made from these: do not edit it by hand |
| `web/` | The site. `web/pkg` and `web/img` are built |

## Start a new game

1. Copy `examples/field` for a game with fighting, or `examples/lamplighter` for anything else, to `examples/NAME`.
   Cargo finds it by itself: `cargo run --release --example NAME`.
2. In its `main.rs` change the title and the scenes in `make`. From the field, also change the name given to
   `SaveStore::new` in `settings.rs`, or the two games share their saved options. From Lamplighter, also change
   `ASSETS` to your copy's folder.
3. Lamplighter has no saved options, levels from files or browser build: take those from the field when you need them.
   For driving, read `physics.rs` and `track.rs` in `examples/viraj`, but start from Lamplighter: the rally does not use `Play`.
4. Delete what the game does not use. The field's `reel.rs` is only its trailer.
5. Write `Play::auto` and `Play::report` early. They let the game play itself under `--bench` and say PASS or FAIL,
   which is how you find out whether it works.

A game implements `Play`: `update` (one frame with a person at the keys), `auto`, `done`, `report` and `focus` (what
the camera follows) are required; `ui`, `sound`, `paused` and the rest have defaults.

What the window's keys do in a game (`Keys` in `src/app.rs`):

| Key | Reaches the game as |
| --- | --- |
| WASD, arrows, left stick | `mv`, as seen on screen: turn it with `scene::screen_to_world` |
| J, left mouse button | `primary` |
| Space, Shift | `secondary` (Shift held is also `sprint`) |
| F, right mouse button | `skills[2]` |
| Q, E | `skills[0]`, `skills[1]`, only if `Play::fixed_camera` is true. Otherwise they turn the camera |
| R | Starts again. With `fixed_camera` it is `secondary`: offer a restart in a menu, with `Ask::Restart` |
| Esc | `UiInput::back` if `Play::has_menu` is true. Otherwise it quits |
| N, B, P, M, L, O, 0 to 4 | Not the game's: time of day, weather, dither, sound, light, outlines, pixel size |

New objects are drawn in a page like `art/field-objects.html`:

1. For a variation of an object that is there, copy its page into your game's folder
   (`examples/lamplighter/art/lantern-out.html` is one), keep everything from
   `//CORE-START` to `//CORE-END`, and replace what is in `var OBJECTS = [`. Ids must be new. For something new, the
   [sprite-stack-object skill](https://github.com/andthattoo/sprite-stack-object-skill) helps, but is not needed.
2. Export into a folder of your own. **The exporter rewrites `objects.json` with only the pages it is given**, so name
   every page whose objects the game uses:
   `node tools/export.js --out examples/NAME/assets art/field-objects.html art/characters.html examples/NAME/art.html`
3. Start the game with `app::main_in("examples/NAME/assets", ...)` instead of `app::main` (and `app::web_in`
   instead of `app::web`). The flat sprites still come from `assets/sprites`.

A lamp in the art (`emissive`) always glows. One that can be put out needs a second object without it: change `Object::def`.

## nOvum: the whole picture first

What Heph asked for, and it holds for the whole screen, not only the part being worked on: calm colour in slow drifts,
a fine grain, no speckle; no black outlines; trees must not block the action; Secret of Mana and Chrono Trigger warmth, a
playable Ghibli film.

For any request about how it looks, one pass, then stop:

1. Render the whole screen (below) and put it beside `docs/field-1.png`.
2. Name the one biggest difference that makes ours read worse. If it is not what the request was about, tell Heph.
3. Fix the request, or that difference if Heph agrees it comes first. Render once more to see that it worked.
4. Show Heph before and after. Do not grade your own picture and go round again: Heph says what is next.

A request that names a small part ("move it 128 px so the trees dont block") is about its reason. Meet the reason.

```
cargo run --release --example genesis -- --export 7 200     # once: out/shard-7.bin
cargo run --release --example growexport                    # once: the grown art
COMPOSE=1 MEADOW_AT=440,600 PLAY=1 MEADOW_CAST=monk OUTLINE=sel \
  target/release/examples/novum --bench --scene meadow --size 640x360 --day 0.7 --frames 60 --shot out/m.png --shot-scale 2
```

- What makes it read: open ground, a few big masses of one kind each, rocks in groups, nothing tall between the camera
  and the player. `docs/field-1.png` is the picture to compare with.
- `COMPOSE=1` (`compose_meadow` in `examples/novum/main.rs`) lays the meadow out that way. It is off by default, so the
  old layout is there to compare. `MEADOW_AT=x,y` moves the start.
- The phone page (`examples/novum/web/index.html`) uses it unless "Old layout" is ticked.
- Fixed after the first pass: speckled tall grass (now the plain painted grass, one colour to a mass), water that was
  mostly white flecks, and rocks the colour of the Monk (now cool grey).
- Next in order: the stair-stepped patches of bare earth on slopes, and the streams, which show as separate pools.

## Rules and traps

- The world is in px, x right and y down the screen; `alt` is height above the ground. One art px is one picture px: do not scale art to
  make it bigger, ask for another size with `Assets::sized`.
- The field's fight steps at a fixed 120 Hz, whatever the frame rate. Time anything that matters in ticks or seconds, not frames.
- After moving an object that is `Motion::Still`, call `Scene::regrid`, or it vanishes at the edge of the picture.
- Only the 16 lights nearest the camera shine, and only as much as it is dark: their `strength` is
  multiplied by the sky's `dark`, 0 at noon, 0.35 at sunset, 1 at night. For a full light at dusk use `1.0 / dark`.
  Most of a light falls in the inner half of its `radius`.
- `Scene::dither` chooses how light, lamp glow and fog fade on the ground: `Pattern::Noise` (the default), `Fine` or `Coarse`,
  and the number of `steps` in a light (6; 4 shows the pattern more). Try it with `--dither fine --light-steps 4`.
- Starting again keeps the old scene's time of day, weather and dither. If they are part of the game, set `Scene::day` every
  frame in `update` and leave `day_secs` at 0.
- Trees hide what stands up to about 190 px behind them at the field's tilt. Keep what must be seen clear, and add the player to
  `Scene::pushers` every frame: what covers a pusher turns see-through.
- `ui::Menu` is in the middle of the picture, over the player. Move `Play::focus` away if the player should be seen.
- Music can be Ogg Vorbis, MP3, FLAC or WAV. Opus does not play, even in a file called `.ogg`.
- Browser builds have no files: read through `susuki::files`, not `std::fs`. Assets, levels and music are packed in.
- `tools/` is Node without packages.

## Browser build

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version VERSION    # the wasm-bindgen version in Cargo.lock
node tools/build-web.js                             # builds the games into web/; add a new one to the list in this file
node tools/serve-web.js                             # then open http://localhost:8080
```

## Before you finish

Run `cargo test --release` and the fight test, and the `--bench` of the game you changed. After a change to drawing also run `--compare`, which should report 0
pixels off, and look at a picture. Say what you could not check: how a game feels and sounds needs a person.
