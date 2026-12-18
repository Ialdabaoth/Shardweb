// Everything that happens after the slices are drawn, in full-screen passes over the low-res picture:
//   fs_lamps   1/8 size: the largest light scale of any lamp pixel in each 8 x 8 block
//   fs_spread  1/8 size: the same, spread two blocks out, so one read tells a pixel whether a lamp is in reach
//   fs_light   the lighting, outline, lamp halo, ground and ground shadow of the skill's lightStack, per pixel
//
// A frame with effects uses fs_lamps_fx and fs_light_fx instead. They read two more pictures from the effects pass:
// `glow_tex`, whose pixels count as lamps for the mask and the halo, and `fx_tex`, which is laid over the finished
// pixel. They are separate entry points, not a switch in the globals, so a frame without effects runs the same
// code, at the same speed, as before effects existed.

struct Globals {
  view: vec4<f32>,     // width, height, squash, the sun's height (z of the unit vector toward it; light.xy is the rest)
  cam: vec4<f32>,      // centre x, y, cos, sin of the camera turn
  shake: vec4<f32>,    // whole px the picture is knocked aside this frame (x, y), how far the ground has moved
  light: vec4<f32>,    // light direction x, y on screen, outline on, lighting on
  ground: vec4<f32>,   // 0 flat colour / 1 city streets / 2 meadow; streets: pitch x, y; meadow: path swing, swing length, half width
  ground2: vec4<f32>,  // streets: block width, height; meadow: the yard's middle x, y and radius
  bg: vec4<f32>,       // flat ground colour 0..255
  world: vec4<f32>,    // world width, height
  wind: vec4<f32>,     // used by slices.wgsl
  wind2: vec4<f32>,
  pushers: array<vec4<f32>, 16>,
  blink: array<vec4<f32>, 128>,
  grade_mul: vec4<f32>,   // the time of day: every pixel but a lamp's is multiplied by rgb (w: 1 if there is one)
  grade_add: vec4<f32>,   // and has this added, 0..255 (w: number of lights)
  lights: array<vec4<f32>, 16>,      // x, y in the world, radius, strength
  light_col: array<vec4<f32>, 16>,   // colour 0..1
  water: vec4<f32>,       // a stream: the y it runs along, its swing, the length of a swing, half its width (0: none)
  weather: vec4<f32>,     // rain 0..1, fog 0..1, dither pattern 0 noise / 2 coarse / 4 fine, steps in a light
  sight: vec4<f32>,       // Scene::sight: cell size in world px, 1 when on, knee height of stub walls in slices
  mood: vec4<f32>,        // on, warmth 0..1, contact shadow 0..1, ambient left in shade
  grid: vec4<f32>,        // the light grid (glow.rs): world px of its corner x, y, the slice its floor is at, 1 when on
}
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var colour_tex: texture_2d<f32>;
@group(0) @binding(2) var info_tex: texture_2d<u32>;
@group(0) @binding(3) var lamp_tex: texture_2d<u32>;
@group(0) @binding(4) var fx_tex: texture_2d<f32>;     // effects: colour times opacity, opacity
@group(0) @binding(5) var glow_tex: texture_2d<f32>;   // effects that shine: their colour
@group(0) @binding(6) var ramps_tex: texture_2d<f32>;  // colour ramps, 4 px a row, darkest first; row 0 unused
@group(0) @binding(7) var sun_map: texture_depth_2d;
@group(0) @binding(9) var grid_tex: texture_2d<f32>;    // the light grid: its layers side by side; rgb = how far each colour still reaches / 128 px
@group(0) @binding(8) var sight_tex: texture_2d<u32>;   // Scene::sight: cap, state (0 hidden, 1 in sight, 2 remembered)    // the sun's view: highest slice on each sunbeam (see sun_mapped)

// Lit by normals: a slice pixel whose sheet came with normals carries its normal on screen in info.b and its ramp and
// light bias in info.a. It is drawn in the band of its ramp the light picks, the way the generator painted it, so
// the cel bands and their hue shifts move with the sun and with every lamp.
const LAMP_UP: f32 = 14.0;   // how high a lamp's light is taken to be, px above the ground

fn info4_at(p: vec2<i32>) -> vec4<u32> {
  let size = vec2<i32>(textureDimensions(info_tex));
  if (p.x < 0 || p.y < 0 || p.x >= size.x || p.y >= size.y) { return vec4<u32>(0u); }
  return textureLoad(info_tex, p, 0);
}
fn normal_of(b: u32) -> vec3<f32> {
  let e = (vec2<f32>(f32(b & 255u), f32(b >> 8u)) - 1.0) / 254.0 * 2.0 - 1.0;
  var n = vec3<f32>(e, 1.0 - abs(e.x) - abs(e.y));
  if (n.z < 0.0) { n = vec3<f32>((1.0 - abs(n.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), n.xy >= vec2<f32>(0.0)), n.z); }
  return normalize(n);
}
// how lit, 0..1, as the generators shade: half-Lambert, a little contrast, plus the pixel's own bias
fn lit_amount(n: vec3<f32>, l: vec3<f32>, a: u32) -> f32 {
  let bias = (f32(a >> 8u) - 128.0) / 254.0;
  return 0.1 + 0.85 * pow(max(dot(n, l) * 0.5 + 0.5, 0.0), 1.4) + bias;
}
// the ramp's band for `t`, 0..255; with no ramp, the painted colour brightened or darkened
fn in_ramp(a: u32, t: f32, painted: vec3<f32>) -> vec3<f32> {
  let r = i32(a & 255u);
  if (r == 0) { return px(painted * (0.55 + 0.7 * t)); }
  let k = i32(clamp(t, 0.0, 0.999) * 4.0);
  return textureLoad(ramps_tex, vec2<i32>(k, r), 0).rgb * 255.0;
}

const LAMP: u32 = 4u;
const SHADOW: u32 = 8u;
const OBJECT: u32 = 16u;
const TERRAIN: u32 = 32u;  // ground heightfield: solid all the way down
const MEMORY: u32 = 64u;   // a remembered place, not in sight now (slices.wgsl)
const FADING: u32 = 128u;  // out of sight, fading away (slices.wgsl)
// A shining effect pixel is a lamp of this light scale: its halo reaches 4 px times this.
const GLOW_K: u32 = 2u;
// In the 1/8-size masks: the largest lamp scale in reach in the low two bits, and this bit where shining effect
// pixels are in reach, so only pixels near an effect pay for reading the glow picture.
const NEAR_GLOW: u32 = 4u;
// A lamp is a few pixels, an effect sprite a few dozen: each of its pixels gives this share of a lamp pixel's light.
const GLOW_GAIN: f32 = 0.4;
// With an ordered dither: the steps in a lamp's glow on the ground, and how much of a step of light is pattern (1: all of
// it, less leaves plain bands between).
const GLOW_STEPS: f32 = 8.0;
const MELT: f32 = 0.8;

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
  return vec4<f32>(f32(i32(vi & 1u) * 4 - 1), f32(i32(vi >> 1u) * 4 - 1), 0.0, 1.0);
}

fn info_at(p: vec2<i32>) -> vec2<u32> {
  let size = vec2<i32>(textureDimensions(info_tex));
  if (p.x < 0 || p.y < 0 || p.x >= size.x || p.y >= size.y) { return vec2<u32>(0u); }
  return textureLoad(info_tex, p, 0).rg;
}
// The colour of a shining effect pixel, 0..1; black where there is none.
fn glow_at(p: vec2<i32>) -> vec3<f32> {
  let size = vec2<i32>(textureDimensions(glow_tex));
  if (p.x < 0 || p.y < 0 || p.x >= size.x || p.y >= size.y) { return vec3<f32>(0.0); }
  return textureLoad(glow_tex, p, 0).rgb;
}
fn height_at(p: vec2<i32>) -> i32 { return i32(info_at(p).r); }
fn is_object(p: vec2<i32>) -> bool { return (info_at(p).g & OBJECT) != 0u; }

@fragment
fn fs_lamps(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
  let base = vec2<i32>(pos.xy) * 8;
  var k = 0u;
  for (var y = 0; y < 8; y++) {
    for (var x = 0; x < 8; x++) {
      let i = info_at(base + vec2<i32>(x, y));
      if ((i.g & LAMP) != 0u) { k = max(k, i.g & 3u); }
    }
  }
  return vec4<u32>(k, 0u, 0u, 0u);
}

// The same, plus the NEAR_GLOW bit for a block that holds shining effect pixels.
@fragment
fn fs_lamps_fx(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
  let base = vec2<i32>(pos.xy) * 8;
  var k = 0u;
  var shining = 0u;
  for (var y = 0; y < 8; y++) {
    for (var x = 0; x < 8; x++) {
      let i = info_at(base + vec2<i32>(x, y));
      if ((i.g & LAMP) != 0u) { k = max(k, i.g & 3u); }
      if (shining == 0u) {
        let c = glow_at(base + vec2<i32>(x, y));
        if (max(c.r, max(c.g, c.b)) > 0.0) { shining = NEAR_GLOW; }
      }
    }
  }
  return vec4<u32>(k | shining, 0u, 0u, 0u);
}

@fragment
fn fs_spread(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
  let p = vec2<i32>(pos.xy);
  let size = vec2<i32>(textureDimensions(lamp_tex));
  var k = 0u;
  var shining = 0u;
  for (var y = -2; y <= 2; y++) {
    for (var x = -2; x <= 2; x++) {
      let q = p + vec2<i32>(x, y);
      if (q.x < 0 || q.y < 0 || q.x >= size.x || q.y >= size.y) { continue; }
      let v = textureLoad(lamp_tex, q, 0).r;
      k = max(k, v & 3u);
      shining |= v & NEAR_GLOW;
    }
  }
  return vec4<u32>(k | shining, 0u, 0u, 0u);
}

fn px(v: vec3<f32>) -> vec3<f32> { return floor(clamp(v, vec3<f32>(0.0), vec3<f32>(255.0)) + 0.5); }

// A number 0..1 for a whole-number place. Integer arithmetic only, so scene.rs computes the very same numbers and
// can plant grass where this file paints grass.
fn hash2(p: vec2<i32>) -> f32 {
  var h = (u32(p.x) * 0x9E3779B1u) ^ (u32(p.y) * 0x85EBCA77u);
  h ^= h >> 15u; h *= 0x2C1B3C6Du; h ^= h >> 12u; h *= 0x297A2D39u; h ^= h >> 15u;
  return f32(h & 0xFFFFu) / 65535.0;
}
// What breaks up the edge between two steps of light, glow or fog at a screen pixel: 0..1. Either random specks, or
// Bayer's ordered pattern, which is fixed to the ground so that it does not slide over it when the camera moves.
// Objects keep the specks: over art as detailed as a tree the pattern looks like a net.
fn grain(p: vec2<f32>, ordered: bool) -> f32 {
  if (!ordered) { return hash2(vec2<i32>(p)); }
  let q = vec2<u32>(vec2<i32>(p - g.shake.xy + floor(g.shake.zw + 0.5)) + 4096);
  let one = ((q.x ^ q.y) & 1u) * 2u + (q.y & 1u);                        // 2 x 2: 0 2 / 3 1, so half of it is a checkerboard
  let two = (((q.x ^ q.y) >> 1u) & 1u) * 2u + ((q.y >> 1u) & 1u);
  if (g.weather.z < 3.0) { return (f32(one) + 0.5) / 4.0; }
  return (f32(one * 4u + two) + 0.5) / 16.0;
}
// Smooth noise 0..1 that changes over about `cell` px.
fn vnoise(p: vec2<f32>, cell: f32) -> f32 {
  let q = p / cell;
  let i = floor(q);
  let f = q - i;
  let u = f * f * (3.0 - 2.0 * f);
  let n = vec2<i32>(i);
  return mix(mix(hash2(n), hash2(n + vec2<i32>(1, 0)), u.x), mix(hash2(n + vec2<i32>(0, 1)), hash2(n + vec2<i32>(1, 1)), u.x), u.y);
}

// The meadow at dusk: a grass floor in a few warm greens, bare earth where the noise runs high (scene.rs plants no
// tufts there), and a trodden path that swings south from a round yard. `Meadow` in scene.rs has the same shapes.
fn meadow_at(w: vec2<f32>) -> vec3<f32> {
  let speck = hash2(vec2<i32>(w));
  let n2 = vnoise(w + vec2<f32>(311.0, 97.0), 53.0);
  let bare = vnoise(w, 190.0) * 0.65 + n2 * 0.35;
  let yard = g.ground2.xy;
  let south = w.y - yard.y;
  var d = length(w - yard) - g.ground2.z;
  if (south > 0.0) {
    let mid = yard.x + g.ground.y * sin(south * 6.2832 / g.ground.z) * clamp((south - 340.0) / 300.0, 0.0, 1.0);
    d = min(d, abs(w.x - mid) - g.ground.w);
  }
  d += (vnoise(w, 11.0) - 0.5) * 7.0;                                // a ragged edge
  if (g.water.w > 0.0) {
    // The stream: it runs east, so its pattern slides that way. Three tones of water from two noises moving at
    // different speeds, glints that come and go, pale foam along the banks, and where the path fords it shallow
    // water over pebbles.
    let dw = abs(w.y - (g.water.x + g.water.y * sin(w.x * 6.2832 / g.water.z))) - g.water.w + (vnoise(w, 9.0) - 0.5) * 5.0;
    if (dw < 0.0) {
      let t = g.wind.w;
      let q = vec2<f32>(w.x - floor(t * 24.0), w.y);
      let q2 = vec2<f32>(w.x - floor(t * 41.0), w.y);
      let n = vnoise(vec2<f32>(q.x, q.y * 2.6), 13.0);
      let n2 = vnoise(vec2<f32>(q2.x, q2.y * 3.4), 6.0);
      let glint = hash2(vec2<i32>(i32(q2.x) / 3, i32(w.y))) > 0.93 && n2 > 0.55;
      if (dw > -2.0 && n2 > 0.42) { return vec3<f32>(150.0, 184.0, 182.0); }
      if (d < 0.0) {
        if (speck > 0.9) { return vec3<f32>(150.0, 140.0, 112.0); }
        if (glint) { return vec3<f32>(196.0, 222.0, 214.0); }
        return select(vec3<f32>(96.0, 132.0, 128.0), vec3<f32>(112.0, 148.0, 140.0), n > 0.5);
      }
      if (glint) { return vec3<f32>(186.0, 220.0, 218.0); }
      if (n > 0.62) { return vec3<f32>(78.0, 128.0, 140.0); }
      if (n > 0.40) { return vec3<f32>(54.0, 98.0, 116.0); }
      return vec3<f32>(40.0, 76.0, 96.0);
    }
    if (dw < 2.5 && d >= 0.0) { return vec3<f32>(60.0, 58.0, 40.0); }   // a wet bank
  }
  if (d < 0.0) {
    if (speck > 0.95) { return vec3<f32>(178.0, 150.0, 110.0); }     // pebbles
    if (speck < 0.08) { return vec3<f32>(126.0, 98.0, 68.0); }
    if (d > -2.5) { return vec3<f32>(128.0, 100.0, 68.0); }          // darker toward the grass
    return vec3<f32>(152.0, 122.0, 84.0);
  }
  if (d < 2.0) { return vec3<f32>(66.0, 66.0, 36.0); }
  let dither = (speck - 0.5) * 0.09;
  if (bare + dither > 0.63) {
    if (speck > 0.93) { return vec3<f32>(132.0, 106.0, 72.0); }
    if (speck < 0.05) { return vec3<f32>(96.0, 78.0, 54.0); }
    let blotch = vnoise(w + vec2<f32>(57.0, 911.0), 19.0) + dither * 3.0;
    if (blotch > 0.66) { return vec3<f32>(102.0, 90.0, 56.0); }       // a little moss
    return select(vec3<f32>(110.0, 88.0, 60.0), vec3<f32>(120.0, 96.0, 64.0), bare + dither > 0.69);
  }
  if (bare + dither > 0.60) { return vec3<f32>(88.0, 82.0, 46.0); }  // thin grass round the bare patches
  let tone = n2 + (speck - 0.5) * 0.25;
  if (tone > 0.62) { return vec3<f32>(96.0, 100.0, 48.0); }
  if (tone > 0.38) { return vec3<f32>(82.0, 90.0, 44.0); }
  return vec3<f32>(70.0, 80.0, 42.0);
}

// The ground under a screen pixel, 0..255: one flat colour, city blocks and streets, or a meadow, drawn from the
// world position.
// The light grid (glow.rs): GRID_N cells of GRID_CELL px a side, GRID_L layers of GRID_LAYER slices.
const GRID_N: i32 = 128;
const GRID_L: i32 = 12;
const GRID_CELL: f32 = 4.0;
const GRID_LAYER: f32 = 8.0;

fn grid_cell(c: vec3<i32>) -> vec3<f32> {
  if (c.x < 0 || c.y < 0 || c.z < 0 || c.x >= GRID_N || c.y >= GRID_N || c.z >= GRID_L) { return vec3<f32>(0.0); }
  return textureLoad(grid_tex, vec2<i32>(c.z * GRID_N + c.x, c.y), 0).rgb;
}

// The light at a point given in cells, smoothed between the eight cells about it: px of reach left, per colour.
fn grid_at(q: vec3<f32>) -> vec3<f32> {
  let f = q - vec3<f32>(0.5);
  let c = vec3<i32>(floor(f));
  let t = f - floor(f);
  let x00 = mix(grid_cell(c), grid_cell(c + vec3<i32>(1, 0, 0)), t.x);
  let x10 = mix(grid_cell(c + vec3<i32>(0, 1, 0)), grid_cell(c + vec3<i32>(1, 1, 0)), t.x);
  let x01 = mix(grid_cell(c + vec3<i32>(0, 0, 1)), grid_cell(c + vec3<i32>(1, 0, 1)), t.x);
  let x11 = mix(grid_cell(c + vec3<i32>(0, 1, 1)), grid_cell(c + vec3<i32>(1, 1, 1)), t.x);
  return mix(mix(x00, x10, t.y), mix(x01, x11, t.y), t.z) * 128.0;
}

fn world_at(p: vec2<f32>) -> vec2<f32> {
  let r = vec2<f32>(p.x - g.view.x * 0.5 - g.shake.x, (p.y - g.view.y * 0.5 - g.shake.y) / g.view.z);
  return floor(g.cam.xy + vec2<f32>(r.x * g.cam.z + r.y * g.cam.w, -r.x * g.cam.w + r.y * g.cam.z));
}

fn ground_at(p: vec2<f32>) -> vec3<f32> {
  if (g.ground.x < 0.5) { return g.bg.rgb; }
  let w = world_at(p);
  if (g.ground.x > 1.5) {
    // Past the world's edge nothing is planted: there it is the dark floor of the wood that stands round the field,
    // with a ragged edge. (The field's own camera never looks this far.)
    let past = max(max(-w.x, w.x - g.world.x), max(-w.y, w.y - g.world.y));
    if (past > (vnoise(w, 23.0) - 0.5) * 24.0) { return select(vec3<f32>(24.0, 30.0, 22.0), vec3<f32>(30.0, 36.0, 25.0), hash2(vec2<i32>(w)) > 0.6); }
    return meadow_at(w);
  }
  if (w.x < 0.0 || w.y < 0.0 || w.x >= g.world.x || w.y >= g.world.y) { return vec3<f32>(16.0, 19.0, 25.0); }
  let pitch = g.ground.yz;
  let block = g.ground2.xy;
  let l = w - floor(w / pitch) * pitch;
  if (l.x < block.x && l.y < block.y) {
    let edge = l.x < 2.0 || l.y < 2.0 || l.x >= block.x - 2.0 || l.y >= block.y - 2.0;
    if (edge) { return vec3<f32>(74.0, 80.0, 94.0); }
    let tile = (i32(l.x) % 16 == 0) || (i32(l.y) % 16 == 0);
    return select(vec3<f32>(52.0, 57.0, 70.0), vec3<f32>(46.0, 51.0, 63.0), tile);
  }
  var road = vec3<f32>(30.0, 34.0, 42.0);
  let across = l.y - block.y - (pitch.y - block.y) * 0.5;          // distance from the middle of the east-west street
  if (l.y >= block.y && abs(across) < 1.0 && i32(w.x) % 24 < 12) { road = vec3<f32>(120.0, 112.0, 84.0); }
  let along = l.x - block.x - (pitch.x - block.x) * 0.4;           // parking line on the north-south street
  if (l.x >= block.x && l.y < block.y && abs(along) < 1.0) { road = vec3<f32>(58.0, 62.0, 72.0); }
  return road;
}

// Halo: every lamp pixel within reach of `p` adds a little of its colour.
fn halo(p: vec2<i32>) -> vec3<f32> {
  var acc = vec3<f32>(0.0);
  let reach = 4 * i32(textureLoad(lamp_tex, p / 8, 0).r & 3u);
  for (var dy = -reach; dy <= reach; dy++) {
    for (var dx = -reach; dx <= reach; dx++) {
      let q = p + vec2<i32>(dx, dy);
      let i = info_at(q);
      if ((i.g & LAMP) == 0u) { continue; }
      let kq = f32(i.g & 3u);
      let rr = 4.0 * kq + 0.3;
      let d = length(vec2<f32>(f32(dx), f32(dy)));
      if (d > rr || d == 0.0) { continue; }
      let w = 1.0 - d / rr;
      acc += textureLoad(colour_tex, q, 0).rgb * 255.0 * (w * w * 0.085 / (kq * kq));
    }
  }
  return acc;
}

// The same, with shining effect pixels as lamps too.
fn halo_fx(p: vec2<i32>) -> vec3<f32> {
  var acc = vec3<f32>(0.0);
  let mask = textureLoad(lamp_tex, p / 8, 0).r;
  let near_glow = (mask & NEAR_GLOW) != 0u;
  let reach = 4 * i32(max(mask & 3u, select(0u, GLOW_K, near_glow)));
  for (var dy = -reach; dy <= reach; dy++) {
    for (var dx = -reach; dx <= reach; dx++) {
      let q = p + vec2<i32>(dx, dy);
      let i = info_at(q);
      var kq = f32(i.g & 3u);
      var shine = vec3<f32>(0.0);
      if ((i.g & LAMP) != 0u) {
        shine = textureLoad(colour_tex, q, 0).rgb;
      } else {
        if (!near_glow) { continue; }
        shine = glow_at(q) * GLOW_GAIN;
        if (max(shine.r, max(shine.g, shine.b)) <= 0.0) { continue; }
        kq = f32(GLOW_K);
      }
      let rr = 4.0 * kq + 0.3;
      let d = length(vec2<f32>(f32(dx), f32(dy)));
      if (d > rr || d == 0.0) { continue; }
      let w = 1.0 - d / rr;
      acc += shine * 255.0 * (w * w * 0.085 / (kq * kq));
    }
  }
  return acc;
}

// Shadows cast by the sun (or moon), found in the picture itself: from a pixel raised `h` px, walk toward the light
// the way a ray from that point would show on screen, rising as the light is high; a pixel on the way whose own
// height stands above the ray (and not so far above that it is something in front, nearer the camera) blocks it.
// Everything with a height casts and takes shadow alike: trees on the ground, a trunk on its neighbour, hills on
// valleys. What is off the picture casts none.
// Sun shadows, two ways.
// Objects: the sun's view (Renderer::draw, slices.wgsl fs_sun) keeps, for every sunbeam, the highest slice it passes
// through. A pixel is in shadow when its own beam passes something higher than itself: that is between it and the sun.
// Ground: what it hides from the camera is solid rock, so a march over the picture's heights toward the sun does.
const SHADOW_REACH: f32 = 140.0;
const SUN_RANGE: f32 = 8192.0;
const SUN_BIAS: f32 = 2.5;
fn sun_way() -> vec3<f32> {
  // x, y: px across the ground a slice of height is slid along the sunbeams; z: 0 when there is no sun to cast
  let flat = length(g.light.xy);
  if (flat < 0.05 || g.view.w <= 0.0) { return vec3<f32>(0.0); }
  return vec3<f32>(-(g.light.xy / flat) / max(g.view.w / flat, 0.17), 1.0);
}
fn sun_mapped(p: vec2<i32>, h: f32) -> bool {
  let way = sun_way();
  if (way.z == 0.0) { return false; }
  let sq = g.view.z;
  let sp = sqrt(max(1.0 - sq * sq, 0.0)) / sqrt(1.0 - 0.75 * 0.75);
  let lift = max(h - 1.0, 0.0) * sp;
  let ground = vec2<f32>(f32(p.x) + 0.5 - g.shake.x - g.view.x * 0.5, (f32(p.y) + 0.5 - g.shake.y + lift - g.view.y * 0.5) / sq);
  let size = vec2<i32>(textureDimensions(sun_map));
  let at = vec2<i32>(floor(ground + vec2<f32>(size / 2) + h * way.xy));
  if (at.x < 0 || at.y < 0 || at.x >= size.x || at.y >= size.y) { return false; }
  return textureLoad(sun_map, at, 0) * SUN_RANGE > h + SUN_BIAS;
}
fn sun_shadow(p: vec2<i32>, h: f32) -> bool {
  if (sun_mapped(p, h)) { return true; }
  let flat = length(g.light.xy);
  if (flat < 0.05) { return false; }
  let u = g.light.xy / flat;
  let tan_up = g.view.w / flat;
  let sq = g.view.z;
  let sp = sqrt(max(1.0 - sq * sq, 0.0)) / sqrt(1.0 - 0.75 * 0.75);
  let step_dir = vec2<f32>(u.x, u.y * sq - tan_up * sp);
  var t = 2.0;
  loop {
    if (t > SHADOW_REACH) { break; }
    let q = vec2<i32>(floor(vec2<f32>(p) + 0.5 + step_dir * t));
    let ray = h + t * tan_up;
    let hit = info_at(q);
    let above = f32(hit.r) - ray;
    if ((hit.g & TERRAIN) != 0u && above > 1.5 && above < 48.0) { return true; }
    t += 1.0 + t * 0.08;
  }
  return false;
}

fn light(pos: vec4<f32>, fx: bool) -> vec4<f32> {
  let p = vec2<i32>(pos.xy);
  let me = info_at(p);
  let me4 = info4_at(p);
  let normal = me4.b != 0u;
  let object = (me.g & OBJECT) != 0u;
  let lamp = (me.g & LAMP) != 0u;
  let lit = g.light.w > 0.5;
  var colour = textureLoad(colour_tex, p, 0).rgb * 255.0;
  var outline = false;

  let shaded = lit && !lamp && sun_shadow(p, f32(me.r));
  // how much of the sun this pixel has, 0..1 (for the mood's warm light and cool shade)
  var sunk = select(1.0, 0.0, shaded);
  if (object) {
    if (lit && !lamp && normal) {
      var amount = lit_amount(normal_of(me4.b), vec3<f32>(g.light.xy, g.view.w), me4.a);
      // in shadow only the sky's light is left: as a face turned away from the sun
      if (shaded) { amount = min(amount, g.mood.w + (f32(me4.a >> 8u) - 128.0) / 254.0); }
      sunk = select(clamp((amount - 0.25) / 0.55, 0.0, 1.0), 0.0, shaded);
      colour = in_ramp(me4.a, amount, colour);
    } else if (lit && !lamp) {
      let k = i32(me.g & 3u);
      let h = i32(me.r);
      let lx = g.light.x;
      let ly = g.light.y;
      let wx = abs(lx);
      var sx = 0;
      if (lx > 0.2) { sx = 1; } else if (lx < -0.2) { sx = -1; }
      var f = 1.0;
      if (height_at(p + vec2<i32>(0, -1)) > h) { f = 0.82 + 0.3 * ly; }               // wall: lit from the front, dim from behind
      if (sx != 0) {
        let toward = height_at(p + vec2<i32>(sx * 2 * k, 0));
        let away = height_at(p - vec2<i32>(sx * 2 * k, 0));
        if (toward >= h + 2 * k) { f *= 1.0 - 0.38 * wx; }                             // in the shade of something taller
        else if (toward < h - k) { f *= 1.0 + 0.28 * wx; }                             // edge facing the light
        if (away < h - k && toward >= h - k) { f *= 1.0 - 0.16 * wx; }                 // edge facing away
      }
      if (ly < -0.2 && height_at(p + vec2<i32>(0, -3 * k)) > h + 4 * k) { f *= 1.0 + 0.3 * ly; }   // shadow from a taller part behind
      if (ly > 0.2 && height_at(p + vec2<i32>(0, 3 * k)) > h + k) { f *= 1.0 - 0.3 * ly; }         // or from one in front
      f *= 0.92;
      if (shaded) { f *= 0.72; }
      sunk = select(0.7, 0.0, shaded);
      colour = px(colour * f * vec3<f32>(0.95, 1.0, 1.06));
    }
  } else if (g.light.z > 0.5) {
    outline = is_object(p + vec2<i32>(-1, 0)) || is_object(p + vec2<i32>(1, 0)) || is_object(p + vec2<i32>(0, -1)) || is_object(p + vec2<i32>(0, 1));
  }

  var acc = vec3<f32>(0.0);
  if (lit) {
    if (fx) { acc = halo_fx(p); } else { acc = halo(p); }
  }
  let m = max(acc.r, max(acc.g, acc.b));
  let ground = floor_colour(pos.xy);
  let ordered = g.weather.z > 0.5 && !object;
  let speck = grain(pos.xy, ordered);

  var out = ground;
  // flat ground in shadow: a cool, darker tone of itself
  if (shaded && !object) { out = px(ground * select(vec3<f32>(0.74, 0.78, 0.88), vec3<f32>(0.62, 0.68, 0.9), g.mood.x > 0.5)); }
  if (object) {
    out = colour;
    if (m >= 3.0 && !lamp) { out = px(colour + acc); }
  } else if (outline) {
    out = vec3<f32>(6.0, 8.0, 14.0);
    // sel-out: the outline in a deep shade of the object's own colour beside it, not black (light.z 2)
    if (g.light.z > 1.5) {
      var near = vec3<f32>(0.0);
      var k = 0.0;
      for (var i = 0; i < 4; i++) {
        let q = p + array<vec2<i32>, 4>(vec2<i32>(-1, 0), vec2<i32>(1, 0), vec2<i32>(0, -1), vec2<i32>(0, 1))[i];
        if (is_object(q)) { near += textureLoad(colour_tex, q, 0).rgb * 255.0; k += 1.0; }
      }
      near = near / max(k, 1.0);
      out = px(near * vec3<f32>(0.34, 0.32, 0.42) + vec3<f32>(4.0, 4.0, 10.0));
    }
    if (m >= 3.0) { out = px(out + acc); }
  } else if (m >= 3.0) {
    var a = floor(min(170.0, m * 1.5) + 0.5) / 255.0;                                  // a translucent glow over the ground
    if (ordered) { a = floor(a * GLOW_STEPS + speck) / GLOW_STEPS; }
    out = px(acc / m * 255.0) * a + ground * (1.0 - a);
  } else if ((me.g & SHADOW) != 0u) {
    out = ground * (1.0 - 120.0 / 255.0);
  }
  // Mood: the sun warm, the shade cool (a painter's split), and contact shadows where things meet: a pixel with
  // near neighbours standing a little above it (a foot on the ground, a trunk's base, a fold) is darker and cooler.
  if (g.mood.x > 0.5 && lit && !lamp && m < 3.0) {
    let day = clamp(g.view.w * 2.5, 0.0, 1.0);
    // cloud shadows: big soft shapes drifting downwind over the land, a cool step darker
    var cw = pos.xy;
    if (object) { cw.y += f32(me.r); }
    let wpos = world_at(cw) - g.wind.xy * (g.wind.w * 6.0) - vec2<f32>(g.wind.w * 7.0, g.wind.w * 2.0);
    let cn = vnoise(wpos, 150.0) * 0.65 + vnoise(wpos + vec2<f32>(91.0, 37.0), 61.0) * 0.35;
    let cloud = floor(clamp((cn - 0.52) * 6.0, 0.0, 1.0) * 3.0 + speck * 0.8) / 3.0 * day;
    out = out * mix(vec3<f32>(1.0), vec3<f32>(0.8, 0.84, 0.95), cloud * 0.8);
    sunk = sunk * (1.0 - cloud * 0.8);
    let warm = vec3<f32>(1.1, 1.02, 0.84);
    let cool = vec3<f32>(0.68, 0.76, 1.18);
    // a figure's own shade side keeps half the coolness, so faces and skin stay warm and alive
    let chill = select(1.0, 0.5, object);
    out = out * mix(vec3<f32>(1.0), mix(mix(vec3<f32>(1.0), cool, chill), warm, sunk), g.mood.y * day);
    let h = f32(me.r);
    var occ = 0.0;
    for (var i = 0; i < 8; i++) {
      let a = f32(i) * 0.785398;
      for (var r = 2; r <= 6; r += 4) {
        let q = p + vec2<i32>(vec2<f32>(cos(a), sin(a)) * f32(r));
        let rise = f32(height_at(q)) - h;
        // what the tilt alone raises a neighbour above (a wall's upper pixel) does not count
        let slope = max(-sin(a), 0.0) * f32(r) * 1.6 + 1.0;
        let over = rise - slope;
        if (over > 0.0 && over < 16.0) { occ += min(over / 4.0, 1.0) * (1.0 - over / 16.0); }
      }
    }
    occ = min(occ / 8.0, 1.0);
    // rim light: an object's edge toward the sun, where its silhouette falls away (the sun behind is the common
    // case at noon), gets a thin warm line
    if (object && sunk > 0.2) {
      let toward = vec2<f32>(g.light.x, g.light.y);
      if (length(toward) > 0.1) {
        let q = p + vec2<i32>(round(normalize(toward) * 1.5));
        if (!is_object(q) || f32(height_at(q)) < h - 6.0) {
          out = out + vec3<f32>(70.0, 52.0, 24.0) * sunk * day * g.mood.y;
        }
      }
    }
    out = out * mix(vec3<f32>(1.0), vec3<f32>(0.55, 0.6, 0.78), occ * g.mood.z);
    // a soft filmic curve: the middle tones deeper, the brightest held back from glare, the greens a touch less
    // acid (pulled toward their own warm ochre)
    let t = clamp(out / 255.0, vec3<f32>(0.0), vec3<f32>(1.0));
    // (Heph 2026-12-18, the diorama look: highlights must reach near white, colour stays rich in the shade)
    var c = t * t * (3.0 - 2.0 * t) * 0.3 + pow(t, vec3<f32>(1.04)) * 0.78;
    let luma = dot(c, vec3<f32>(0.3, 0.59, 0.11));
    let acid = clamp((c.g - max(c.r, c.b)) * 2.0, 0.0, 1.0) * sunk;
    c = mix(c, vec3<f32>(luma * 1.08, luma * 1.02, luma * 0.7), acid * 0.1 * g.mood.y);
    // depth haze: low ground (valleys, shores, cave floors seen from above) a touch paler and cooler
    let haze = select(clamp(1.0 - h / 48.0, 0.0, 1.0) * 0.1 * g.mood.y * day, 0.0, object && (me.g & TERRAIN) == 0u);
    c = mix(c, vec3<f32>(0.62, 0.7, 0.82), haze);
    // a faint vignette: the eye drawn in
    let uv = pos.xy / g.view.xy - 0.5;
    c = c * (1.0 - 0.28 * g.mood.y * dot(uv, uv));
    out = px(c * 255.0);
  }
  // The time of day colours everything but the lamps. Near a light the pixel goes back toward what it was before
  // that, tinted by the light: by night a lantern stands in a pool of its own daylight, and whoever walks into it
  // is lit. The light falls on the ground under the pixel, which for an object is as far below it as it is high.
  if (g.grade_mul.w > 0.5 && !lamp) {
    let plain = out;
    out = out * g.grade_mul.rgb + g.grade_add.rgb;
    let count = i32(g.grade_add.w);
    if (count > 0 || g.grid.w > 0.5) {
      var at = pos.xy;
      if (object) { at.y += f32(me.r); }
      let w = world_at(at);
      var lit_by = vec3<f32>(0.0);
      var grid_add = vec3<f32>(0.0);
      var lamp_lit = vec3<f32>(0.0);
      var share = 0.0;
      var n = vec3<f32>(0.0, 0.0, 1.0);
      if (normal && object) { n = normal_of(me4.b); }
      for (var i = 0; i < count; i++) {
        let l = g.lights[i];
        let d = length(w - l.xy) / l.z;
        if (d >= 1.0) { continue; }
        // steps of brightness, not a smooth fade: the picture is pixel art
        let a = floor((1.0 - d) * (1.0 - d) * l.w * g.weather.w + 0.5 + (speck - 0.5) * select(0.6, MELT, ordered)) / g.weather.w;
        lit_by += g.light_col[i].rgb * a;
        if (normal && object) {
          // the way to the lamp, turned as the camera turns, as the normals are
          let d = l.xy - w;
          let up = LAMP_UP - f32(me.r);
          let to = normalize(vec3<f32>(d.x * g.cam.z - d.y * g.cam.w, d.x * g.cam.w + d.y * g.cam.z, up));
          lamp_lit += g.light_col[i].rgb * a * in_ramp(me4.a, lit_amount(n, to, me4.a), plain);
        }
        share += a;
      }
      if (g.grid.w > 0.5) {
        // the light grid: read a cell's width off the surface, the way it faces (inside a solid thing it is dark)
        let turned = vec3<f32>(n.x * g.cam.z + n.y * g.cam.w, -n.x * g.cam.w + n.y * g.cam.z, n.z);
        let q = vec3<f32>((w - g.grid.xy) / GRID_CELL, (f32(me.r) - g.grid.z + 5.0) / GRID_LAYER) + turned * vec3<f32>(1.0, 1.0, 0.6);
        let reach = grid_at(q);
        let most = max(reach.r, max(reach.g, reach.b));
        if (most > 0.5) {
          // brightness from the reach left, in steps; the colour is whatever channels got this far
          let e = pow(most / 56.0, 1.5);
          let a = min(floor(e * g.weather.w + 0.5 + (speck - 0.5) * select(0.6, MELT, ordered)) / g.weather.w, 1.1);
          let col = reach / most;
          // By night the light gives a thing back its own colours, as a lamp does. By day the sun has done that
          // already: the light only adds its colour on top, or a red glow would take the green out of grass.
          let night = clamp((1.0 - dot(g.grade_mul.rgb, vec3<f32>(0.333))) * 2.0, 0.0, 1.0);
          grid_add += col * a;
          let an = a * night;
          lit_by += col * an;
          if (normal && object) {
            // it comes from where the grid is brighter
            let c = vec3<i32>(floor(q));
            let lum = vec3<f32>(0.4, 0.4, 0.2);
            let grad = vec3<f32>(
              dot(grid_cell(c + vec3<i32>(1, 0, 0)) - grid_cell(c - vec3<i32>(1, 0, 0)), lum),
              dot(grid_cell(c + vec3<i32>(0, 1, 0)) - grid_cell(c - vec3<i32>(0, 1, 0)), lum),
              dot(grid_cell(c + vec3<i32>(0, 0, 1)) - grid_cell(c - vec3<i32>(0, 0, 1)), lum)) + vec3<f32>(0.0, 0.0, 0.004);
            let to = normalize(vec3<f32>(grad.x * g.cam.z - grad.y * g.cam.w, grad.x * g.cam.w + grad.y * g.cam.z, grad.z));
            lamp_lit += col * an * in_ramp(me4.a, lit_amount(n, to, me4.a), plain);
          }
          share += an;
        }
      }
      if (share > 0.0) {
        let a = min(share, 1.0);
        if (normal && object) {
          out = mix(out, lamp_lit / share * 1.12, a);
        } else {
          out = mix(out, plain * (lit_by / share) * 1.12, a);
        }
        // light that is added, not only daylight given back: a fire or a spell brightens what is near it even at
        // noon, in its own colour (Heph 2026-12-18: "emission that actually affects the local lighting")
        out = min(out + plain * lit_by * 0.6 + lit_by * 14.0, vec3<f32>(255.0));
      }
      out = min(out + plain * grid_add * 0.55 + grid_add * 20.0, vec3<f32>(255.0));
    }
  }
  // Fog: drifts of it roll downwind over everything, thicker in places, in a few steps of thickness.
  if (g.weather.y > 0.0) {
    let t = g.wind.w;
    let w = world_at(pos.xy) - g.wind.xy * (t * 16.0);
    let n = vnoise(w, 110.0) * 0.6 + vnoise(w + vec2<f32>(t * 9.0, 0.0), 41.0) * 0.4;
    var a = g.weather.y * (0.2 + 1.1 * n);
    a = floor(clamp(a, 0.0, 0.85) * 7.0 + speck * 0.9) / 7.0;
    var veil = vec3<f32>(172.0, 180.0, 188.0);
    if (g.grade_mul.w > 0.5) { veil = veil * g.grade_mul.rgb + g.grade_add.rgb; }
    out = mix(out, veil, select(a, a * 0.45, lamp));
  }
  // Rain: the picture goes a little darker and bluer, short slanted streaks fall across it, and drops splash on
  // the ground. The streaks are fixed to the world, not the screen, so they do not slide when the camera moves.
  if (g.weather.x > 0.0) {
    let rain = g.weather.x;
    let t = g.wind.w;
    out = out * mix(vec3<f32>(1.0), vec3<f32>(0.82, 0.87, 0.95), rain);
    let c = g.cam.xy;
    let s = pos.xy + floor(vec2<f32>(c.x * g.cam.z - c.y * g.cam.w, (c.x * g.cam.w + c.y * g.cam.z) * g.view.z));
    let column = i32(floor(s.x + s.y * 0.3));
    let h = hash2(vec2<i32>(column, 11));
    let fall = (s.y - t * (250.0 + 150.0 * h)) / 96.0 + h * 7.0;
    let which = i32(floor(fall));
    if (fract(fall) < (6.0 + 6.0 * h) / 96.0 && hash2(vec2<i32>(column, which)) < 0.05 + 0.22 * rain) {
      out = mix(out, vec3<f32>(196.0, 212.0, 232.0), 0.42);
    } else if (!object) {
      let w = world_at(pos.xy);
      let beat = i32(floor(t * 9.0));
      let cell = vec2<i32>(floor(w / 3.0));
      if (hash2(cell + vec2<i32>(beat * 131, beat * 57)) > 1.0 - 0.012 * rain) { out = mix(out, vec3<f32>(190.0, 206.0, 226.0), 0.5); }
    }
  }
  // hit flash: an object or sprite pixel goes toward white, whatever the lighting and the dusk made of it
  let flash = me.g >> 8u;
  if (object && flash != 0u) { out = mix(out, vec3<f32>(255.0), f32(flash) / 255.0); }
  // Sight: of a cavern only the hollow one stands in is drawn (slices.wgsl leaves the rest out); the bare ground
  // round it is dark, and places one has been but cannot see now are drawn as a memory: their own colours, dim and
  // grey, untouched by the light of now.
  if (g.sight.y > 0.5) {
    var mem = (me.g & MEMORY) != 0u;
    var base = colour;
    if (!object) {
      let w = world_at(pos.xy);
      let size = vec2<i32>(textureDimensions(sight_tex));
      let c = vec2<i32>(floor(w / g.sight.x));
      var v = vec2<u32>(0u);
      if (c.x >= 0 && c.y >= 0 && c.x < size.x && c.y < size.y) { v = textureLoad(sight_tex, c, 0).rg; }
      if (v.y == 0u) { out = floor(out * g.sight.w); }
      mem = v.y == 2u;
      base = ground;
    }
    if (object && (me.g & FADING) != 0u) { out = floor(out * g.sight.w); }
    if (mem) {
      let grey = dot(base, vec3<f32>(0.3, 0.59, 0.11));
      out = floor(mix(vec3<f32>(grey), base, 0.3) * 0.38 + vec3<f32>(4.0, 6.0, 14.0));
    }
  }
  out = shade(pos.xy, out, me);
  // effects go over everything: fx.a of the scene is hidden, fx.rgb is added
  if (fx) {
    let f = textureLoad(fx_tex, p, 0);
    out = out * (1.0 - f.a) + f.rgb * 255.0;
  }
  return vec4<f32>(out / 255.0, 1.0);
}

@fragment
fn fs_light(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> { return light(pos, false); }

@fragment
fn fs_light_fx(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> { return light(pos, true); }
