<p align="center"><img src="docs/logo.svg" alt="Susuki" width="520"></p>

# Susuki

**An agent-friendly game engine for pixel-art games, running on WebGPU.** Susuki draws worlds made of sprite stacks (pixel-art objects built from
flat slices, so they turn and tilt like 3D while every pixel stays hand-placed) on the GPU, in Rust with `wgpu`.
The same code runs in a browser tab through WebGPU and as a desktop program.

- **Made to be worked on by coding agents.** Art, levels and games are code and text files, with no editor to click
  through. Every run can be checked without a window: screenshots, video, sound and pass/fail tests from the command
  line. Agents start at [AGENTS.md](AGENTS.md).
- **Pixel-exact.** Everything is drawn into a low-resolution picture and scaled up by whole pixels: objects, light,
  weather and UI share one pixel grid. No sub-pixel smear, no mixed pixel sizes.
- **Fast.** One instanced quad per slice, depth from height, no sorting: the field below draws 118,000 slices in
  2 ms on a desktop GPU.
- **A camera that turns and tilts**, from straight down to almost a side view.
- **Built in:** wind that bends grass and trees, time of day and night lights, rain and fog, flat sprites and
  particles, collisions, levels as JSON files, a pixel UI layer with menus, keyboard, mouse and gamepad, and sound
  with wind and rain that follow the scene's weather.
- **Art as code.** Objects come from the [sprite-stack-object skill](https://github.com/andthattoo/sprite-stack-object-skill):
  slice sheets, moving parts, walk frames, blinking lamps.

It is a prototype: four starter games, tested on one desktop GPU and briefly in one Chromium
browser. See "Not done yet" below.

**[Play the demos in your browser: susuki.baylel.games](https://susuki.baylel.games)**

## In a browser

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli          # at the wasm-bindgen version in Cargo.lock
node tools/build-web.js                 # builds the field, Rainstrike and Aegean Rally into web/
node tools/serve-web.js                 # then open http://localhost:8080
```

The page needs a browser with WebGPU. Assets and levels travel in one pack file inside the build.

## What is in the repository

The engine is a library (`src/lib.rs`). It knows no game. `src/main.rs` is its own viewer: a city of 10,000
objects. Starter games are built on it, to play, read and copy
(AGENTS.md says how to start a new one from them):

- `examples/field`: a windy meadow at dusk where a swordsman walks a path through a torii to a shrine and fights
  the seven bandits waiting there.
- `examples/lamplighter`: a small quiet game without fighting. Light eight stone lanterns before night falls. A coding
  agent made its first version from [the prompt on the site](https://susuki.baylel.games).
- [Rainstrike](examples/rainstrike/), a harbor brawler with six districts, paired throws and a controllable camera.
- [Aegean Rally](examples/viraj/): 26 cars and ten stages, with suspension and tire physics, rivals, damage, night
  driving and a spoken co-driver.

![the lamplighter by a burning lantern in the dark meadow](docs/lamplighter.png)

![a rally car over a crest on the Bozburun coast](docs/viraj.png)

![wading through thick grass](docs/field-1.png)
![a hit in the shrine yard](docs/field-3.png)

(Also docs/field-2.png, a hit on the path, and docs/field-4.png, at the shrine. All four are 640 x 360 pictures
drawn off-screen with a stand-in player at the keys, saved at twice their size: frames 215, 342, 1147 and 2150 of
`cargo run --release --example field -- --bench`.)

## Run it

Aegean Rally's art and music make up most of the repository: a plain `git clone` downloads about 290 MB. Without that
game it is about 20 MB:

```
git clone --filter=blob:none --no-checkout https://github.com/Baylel-Games/susuki
cd susuki
git sparse-checkout set --no-cone '*' '!examples/viraj/**'
git checkout main
```

`git sparse-checkout disable` fetches the rally too, later.

```
cargo run --release --example field     # the playable field
cargo run --release --example lamplighter
cargo run --release --example rainstrike
cargo run --release --example viraj     # Aegean Rally
cargo run --release                     # the engine's viewer: a window with the city
```

The `assets` folder is in the repository. To rebuild it (the skill's example page is not in this repository; it
comes with the sprite-stack-object skill):

```
node tools/export.js path/to/sprite-stack-viewer.html art/field-objects.html art/characters.html   # objects: the city's five, the field's ten, the characters
node tools/make-sprites.js   # flat sprites: assets/sprites
```

`tools/export.js` with no pages exports only the skill's example page (the city's objects), which is not enough for
the field. A page may have any file name; a last argument that is not an existing file is the folder to write to. `node tools/make-sprites.js out/x --contact` also writes enlarged contact sheets to look at.

Field keys: WASD or arrows run (as seen on screen), the left mouse button (or J) strikes, the right one (or F) guards,
Q whirls, E looses a gale, R, Space or Shift dashes, Esc pauses, M turns the sound off and on. The camera follows the player and
stays as it is (`--tilt DEG` starts it at another angle; a game chooses this with `Play::fixed_camera`). 1-4 pixel size, 0 zoom out, L lighting, O outline. The title bar shows the player's health and how many bandits are left.

City window keys: WASD or arrows move, Q/E turn, T/G tilt, 1-4 pixel size, 0 zoom out, Space auto camera, L lighting, O outline, Esc quit.
The title bar shows objects in view, slices drawn and frame times.

```
cargo run --release -- --bench                  # no window: timings for a 960 x 540 picture
cargo run --release -- --bench --fit            # the whole city in one picture, every object in view
cargo run --release -- --compare                # draw each object like the skill's viewer and count differing pixels
cargo run --release -- --help                   # every flag, and the test scenes (sway-test, sprite-test)

cargo run --release --example field -- --bench                      # a stand-in player walks the field and fights; timings at the end
cargo run --release --example field -- --bench --scene fight-test   # a scripted fight in a small arena, with PASS/FAIL checks
```

`cargo run --release --example field -- --bench --size 640x360 --frames N --shot f.png --shot-scale 2` saves frame N of that walk; the frame
numbers of its hits and stops are printed at the end of a run. `--frames N` works the same way in the fight test: it
stops the script early and reports only the checks it got to (`--shot-frame N` saves frame N and runs on to the end).

## Saves

Games can save their own Serde snapshots to a versioned JSON progress slot, with a backup that
is used when the save is damaged. The same calls write files on the desktop and local storage in
a browser. See [the save guide](docs/saves.md) and run `cargo run --example save` for a console
example. Games decide when to save and how to restore; the field keeps only its options.

## Levels, weather, gamepad, browser

- **Levels are files.** `src/level.rs` saves and loads a scene as JSON: every still object (id, place, turn,
  paint), the ground, wind, time of day, lights, weather, named marks (where the player and the bandits start, a
  route) and walls. The field plays `levels/field.json`; `--level FILE` plays another, `--save-level FILE`
  plants the field by rule (`examples/field/field.rs`) and writes it. Edit the file, run again. There is no
  in-window editor.
- **Time of day.** `Scene::day` (0 midnight, 0.5 noon) colours the picture, and `Scene::lights` give back the
  painted colours round them by night, on the ground and on whoever walks in. The field starts at sunset and a
  day takes six minutes; `--day T` holds a time, N in a window runs it forward.
- **Water and weather.** A meadow can have a stream (the field's path fords one; it does not slow anybody).
  `--rain X` and `--fog X` (0 to 1), or B in a window, go through clear, rain, fog and both.
  `--dither fine` or `coarse`, or P in a window, fades light, lamp glow and fog on the ground in a checkered
  pattern instead of random specks, and `--light-steps N` sets how many steps a light has (`Scene::dither`).
- **Fighters are sprite stacks.** `art/characters.html` draws the swordsman and the bandit as stacks, one object
  per animation; the game uses them when the assets have them and the flat sprites otherwise.
- **Sound.** `src/sound.rs` (over [rodio](https://github.com/RustAudio/rodio)) plays short clips left and right, loops
  a piece of music, and makes wind and rain as it goes: the wind swells with the same gusts that bend the grass
  where the player stands. A game says `has_sound` and plays its sounds in `Play::sound`. The field makes its fight
  sounds from noise and tones (`examples/field/sounds.rs`), so the only sound file is its music,
  `music/field.ogg` (Vorbis; `.mp3`, `.flac` or `.wav` work too, Opus does not). In the browser build it is part of the
  download. Nothing sounds
  before the first key or click, M or `--mute` turns it off, and `--bench --wav FILE` writes a run's sound to a file.
- **Video.** `--bench --video FILE` films a run at 60 frames a second without loss (needs ffmpeg), and a game can direct its
  own camera through `Play::camera`. `node tools/make-reel.js` films the field's trailer and cuts it to the music.
- **Gamepad.** Left stick or d-pad moves, right stick turns and tilts the camera (not in the field), A/X or the right trigger
  strikes, B or a bumper dashes, Y whirls, a press of the right stick looses a gale, the left trigger
  guards, Start starts again. Written without a pad to hand: untested.
- **Browser (WebGPU).** `node tools/build-web.js` then `node tools/serve-web.js` and open
  http://localhost:8080. Setup once: `rustup target add wasm32-unknown-unknown` and `cargo install
  wasm-bindgen-cli` at the wasm-bindgen version in Cargo.lock. Assets and levels travel in one pack
  (`src/files.rs`). `?day=0&rain=1` after the address sets flags. Seen running in one Chromium browser.
- **UI layer.** `src/ui.rs` draws rectangles, bars and text (a built-in 5 x 7 font) in the picture's own pixels, in
  one pass over the finished picture. It has icons, key caps, fades, `Ui::over` to put something over a thing in the
  world, and a `Menu` of buttons, sliders and switches that keys, mouse and gamepad work. A game fills it each
  frame in `Play::ui` and can ask to restart or quit. The field uses it for health, spirit, a bar with the
  abilities, their keys and whether they are ready, tips that teach each ability when it first helps, and title,
  pause (Esc), options, controls, won and lost screens (`examples/field/hud.rs`);
  `--ui title|pause|options|controls|won|lost` shows one for a picture. The options (volumes, screen shake, tips) are
  kept with the engine's saves (`examples/field/settings.rs`).
- **Object grid.** Still objects are kept in 96 px squares, so a frame looks only at the squares in view. The
  picture is identical; on the field it makes no measurable difference, since nearly all the time there goes to
  writing 120,000 slices. Larger worlds have not been timed.

![the pause screen](docs/ui-pause.png)
![the options](docs/ui-options.png)
![the abilities and a tip](docs/ui-abilities.png)
![night at the shrine](docs/field-night.png)
![rain and fog at dawn](docs/field-rain.png)

## The field

- **Skills** (`examples/field/game.rs`). A *guard* raised just before a cut lands turns it aside and leaves the bandit
  stunned for about a second; it is free. A *whirl* cuts everyone round the player twice. A *gale* is a wave of wind
  that runs along the ground, flattens the grass and hits everyone in its way once. Whirl and gale cost one spirit
  each (three boxes under the health bar); cuts that land give a quarter back, a turned blow a whole one, and it
  fills slowly by itself.
- **Scenery** (`art/field-objects.html`, drawn with the skill): grass, pampas, maple, pine, rock, stone lantern,
  torii, shrine, fence, banner, three paints each. `examples/field/field.rs` places about 34,500 of them by rule from a seed:
  grass in drifts with clearings, pampas in clumps, trees by kind, a fenced yard.
- **The edge**: a belt of trees stands inside the world's edge, with walls (not drawn) along its inner side, 96 px
  in, and a fence where the path leaves southward. The camera stops where its picture would show past the world's
  edge; beyond it the ground shader paints only dark.
- **Ground**: painted by the light shader from the world position (grass floor, bare earth, a path, the yard). The
  same noise is computed in Rust, so tufts are planted where grass is painted.
- **Wind**: swaying objects are bent by moving their slices sideways by whole pixels, more the higher the slice, with
  gusts that roll across the field. Fighters push grass aside, and grass and pampas they stand in are trodden down:
  the slice shader leaves out the upper slices near a fighter (all but the lowest 3 px within 15 px, more further
  out) and darkens the rest, so a fighter in thick grass stands in a dark hollow and is seen whole.
- **Sizes**: the buildings and trees were drawn small next to the 30 px characters. Stretching them when they are
  drawn (`Object::scale`, which still exists) makes their pixels bigger than everything else's, so instead the
  exporter redraws them at the sizes the field wants (`sizes: [1.5, 2]` in the page gives `id@1.5` and `id@2`,
  enlarged slice by slice with the Scale2x rule) and the field asks for the nearest (`Assets::sized`). Every pixel
  on screen is one size.
- **Characters and effects** (`tools/make-sprites.js`): flat sprites in 8 directions, drawn into the same picture and
  depth buffer as the slices, so they go behind and in front of things without sorting. Slash arcs, sparks, blood,
  dust and falling petals are CPU particles.
- **The fight** (`examples/field/game.rs` on the engine's `src/collide.rs`): a fixed 120 Hz step; circles and boxes that cannot be walked
  through; a slash that hits what is in its arc; knockback, hit flash, hit-stop and screen shake. Bandits come at the
  player's side as the picture shows it, not from above or below, where one fighter hides the other. The dead fall
  to one side and go dark.

## How it draws

- **One quad per slice.** Every slice of every object in view is one instance in a single draw call. Slices are trimmed
  to the rectangle their pixels cover and packed into one atlas.
- **No sorting.** A slice's depth is how far it is raised. At any one screen pixel, the slice raised further is the one
  nearer the camera, so the depth buffer gets overlaps right between slices, parts and objects alike.
- **The same pixels as the skill.** The fragment shader finds the slice pixel under a screen pixel exactly as the
  skill's JavaScript does (un-squash, un-rotate, floor), and the picture is drawn at one screen pixel per slice pixel,
  then stretched over the window.
- **Lighting is one full-screen pass.** The slice pass also writes each pixel's height. The light pass reads the heights
  around a pixel for walls, shade and lit edges, draws the outline, and adds the lamp halos. A 1/8-size mask of where
  lamps are keeps the halo loop off pixels no lamp can reach.
- **Animation is data.** `tools/export.js` samples the skill's motion functions (`turn`, `move`, `lift`, `bob`) 120 times
  a second over the object's loop. Walk frames pick a sheet by time; blinking lamps are switched in the shader.

## What was measured

On an RTX 5080 (Vulkan), release build, off-screen, 10,104 objects in the city. "Frame" is building the slice list on
one CPU core, uploading it, and waiting for the GPU to finish.

| Picture | Objects in view | Slices drawn | Frame | GPU part |
| --- | --- | --- | --- | --- |
| 960 x 540 | 374 | 14,000 | 0.5 ms | 0.2 ms |
| 1920 x 1080 | 1,330 | 50,000 | 1.3 ms | 0.65 ms |
| 5504 x 3620 (whole city) | 10,104 | 375,000 | 9.2 ms | 5.5 ms |

A city of 100,000 objects with a 1920 x 1080 picture takes 1.6 ms a frame: objects out of view cost only the check that
skips them.

`--compare` against the skill's own renderer, 15 pictures: no pixel differs by more than 2 levels out of 255; 250 of
904,000 pixels differ at all (rounding in the halo).

The field, 34,527 objects, with the stand-in player walking and fighting:

| Picture | Objects in view | Slices drawn | Frame | GPU part |
| --- | --- | --- | --- | --- |
| 960 x 540 | 6,400 | 118,000 | 2.0 ms | 0.14 ms |
| 1920 x 1080 | 25,500 | 478,000 | 6.7 ms | 0.45 ms |

The field's camera looks down from 30 degrees, which shows twice as much ground as the city's view and draws a
layer for every px of height (at the city's tilt the same walk takes 1.0 ms). Most of the field's frame is the CPU walking all 34,500 objects to find the ones in view and writing their slices;
there is no grid to skip the far ones yet. The game step itself takes 0.003 ms.

The `--compare` figures above were for the city's five objects. With the field's ten and their 16 redrawn sizes there are 93 pictures, and
still no pixel differs by more than 2 levels (swaying objects are compared standing still, since the skill's viewer
has no wind).

## Not done yet

- The field was built without anyone playing it: everything about its feel (run speed, slash timing, hit-stop,
  shake, knockback, wind, how dangerous the bandits are) was set from still pictures and numbers, and has been
  played only briefly since. None of it is tuned by hand yet.
- The skills have numbers set the same way. They are drawn with the swing's pictures, having none of their own, and
  bandits do not know about them: nobody dodges a gale. The sounds were balanced by measuring recordings, not by ear.
- The bandits fight back but are simple: two close with the player while the rest pace round the fight, their cuts
  come one after another, and a bandit that has been staggered takes the next hits standing and swings through
  them. A stand-in player that never dodges dies in the yard; one that dashes away from every raised sword is
  never hit, so the balance for a person at the keys is a guess. They walk straight to their place with no
  path-finding, there is one kind of bandit. There is no key rebinding, and the font has
  only the letters from space to ~.
- Whatever stands in front of a fighter (a tree, the torii, the shrine, a lantern) is drawn with most of its pixels
  left out over the fighter's body, so they show through a dotted window; how that looks in motion has not been
  seen. A character directly behind another character is still hidden. The trodden hollow follows a fighter at
  once and springs back at once behind them: there is no trail.
- Characters are lit as one flat height. Scenery comes in two or three sizes of each kind, not any size.
- The slash arc is one picture turned to the facing; it keeps playing during hit-stop. Particles do not collide with
  objects. Dead bodies lie where they fall and can overlap a lantern; they leave no blood on the ground. The light
  that arcs and sparks throw on the ground is faint against the field's bright ground. Fallen maple petals are the
  red of blood.
- The walls at the edge of the field are not drawn: what stops the player is the line where the belt of trees begins.
  Seen whole (a picture far larger than the game's) the planting still ends on a straight line at the world's edge.
- Bent grass only shifts sideways and sinks; a shadow follows a quarter of its object's bend, not all of it.
- Only tested on one machine (Windows, Vulkan), and the browser build in one browser, for a few seconds.
- The stacked fighters have not been watched in motion. Their sword is shorter than the flat sprites', the dash
  pose reads weakly from the front, the slash has a streak baked in under the game's own arc, and the dead no
  longer go dark.
- Rain and fog are drawn over the picture only: nothing gets wet, grass does not react, lights do not cut the fog.
  The stream is paint on the ground: no splashes, no slowing, no bridge.
- Lights are limited to the 16 nearest the camera and cast no shadows.
- The slice list is rebuilt for every object in view every frame. Objects that did not move could keep theirs.
- Drawing the top slice first was meant to let the GPU skip hidden pixels; it made no measurable difference.
- Shadows fall on the ground only, not on roofs. Objects that overlap in the world cut into each other.
- The streets and the meadow are drawn by the ground shader; there is no tile map.

## License

MIT, see [LICENSE](LICENSE). That includes the music. The exception is the recorded engine sounds in Aegean Rally
(`examples/viraj/art/engines.wav`): they are made from recordings under CC BY 3.0 and CC0, whose authors are named in
[engine-credits.txt](examples/viraj/art/engine-credits.txt). Keep that file with them.
