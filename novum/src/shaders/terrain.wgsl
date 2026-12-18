// Terrain: ground with height, drawn per pixel from a heightfield (Scene::terrain) before the sprite stacks, into the
// same colour, info and depth pictures, so the stacks stand on it and the light pass lights it by its normals like
// any lit object pixel.
//
// For each screen pixel the shader walks down the view ray from the top of the terrain: a point raised h slices
// shows at this pixel where its place on the ground is `on_ground(pixel, h * spacing)`. The first height at which
// the ground there is solid is what is seen (the camera is orthographic, so along one pixel higher is nearer). The
// depth is that of a slice raised as far, as the stacks' is, so a stack stands in front of the ground it stands on.

struct Globals {
  view: vec4<f32>,     // width, height of the low-res picture, squash, sun z
  cam: vec4<f32>,      // centre x, y in the world, cos and sin of the camera turn
  shake: vec4<f32>,    // whole px the picture is knocked aside (x, y)
  light: vec4<f32>,
  ground: vec4<f32>,
  ground2: vec4<f32>,
  bg: vec4<f32>,
  world: vec4<f32>,
  wind: vec4<f32>,     // w: seconds, for the water
}
@group(0) @binding(0) var<uniform> g: Globals;
// per cell: ground top in slices, water surface in slices (0: none)
@group(0) @binding(1) var height_tex: texture_2d<f32>;
// per cell: ramp of the top, ramp of the walls, ramp of water, unused
@group(0) @binding(2) var cover_tex: texture_2d<u32>;
@group(0) @binding(3) var ramps_tex: texture_2d<f32>;
// px a cell, the highest top in slices, cells across, cells down
@group(0) @binding(4) var<uniform> p: vec4<f32>;

const SQUASH: f32 = 0.75;          // app.rs SQUASH
const DEPTH_RANGE: f32 = 1024.0;   // render.rs DEPTH_RANGE
const OBJECT: u32 = 16u;
const TERRAIN: u32 = 32u;

struct Out {
  @builtin(position) pos: vec4<f32>,
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
  var out: Out;
  let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
  out.pos = vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
  return out;
}

// px a slice is raised on screen (app::tilted)
fn spacing() -> f32 {
  return sqrt(max(1.0 - g.view.z * g.view.z, 0.0)) / sqrt(1.0 - SQUASH * SQUASH);
}

fn on_ground(s: vec2<f32>, lift: f32) -> vec2<f32> {
  let t = vec2<f32>(s.x - g.shake.x - g.view.x * 0.5, (s.y + lift - g.shake.y - g.view.y * 0.5) / g.view.z);
  return g.cam.xy + vec2<f32>(t.x * g.cam.z + t.y * g.cam.w, -t.x * g.cam.w + t.y * g.cam.z);
}

fn cell_at(c: vec2<i32>) -> vec4<f32> {
  if (c.x < 0 || c.y < 0 || c.x >= i32(p.z) || c.y >= i32(p.w)) { return vec4<f32>(0.0); }
  return textureLoad(height_tex, c, 0);
}

// ground top and water surface at a place in the world, between the cells round it
fn heights(w: vec2<f32>) -> vec2<f32> {
  let f = w / p.x - 0.5;
  let c = vec2<i32>(floor(f));
  let t = f - floor(f);
  let a = cell_at(c);
  let b = cell_at(c + vec2<i32>(1, 0));
  let d = cell_at(c + vec2<i32>(0, 1));
  let e = cell_at(c + vec2<i32>(1, 1));
  // the Void is no height to lean toward: a shore stays a cliff and does not slope to nothing
  let top = mix(mix(a.x, b.x, t.x), mix(d.x, e.x, t.x), t.y);
  let land = mix(mix(f32(a.x > 0.0), f32(b.x > 0.0), t.x), mix(f32(d.x > 0.0), f32(e.x > 0.0), t.x), t.y);
  let water = max(max(a.y, b.y), max(d.y, e.y));
  // the shore wanders a little between cells, in px-sized bites, instead of stepping along the grid
  let edge = 0.5 + (hash(floor(w / 3.0)) - 0.5) * 0.35 + (hash(floor(w / 11.0) + 7.0) - 0.5) * 0.25;
  let inner = select(0.0, top / max(land, 1e-3), land > edge);
  return vec2<f32>(inner, select(0.0, water, land > edge && water > 0.0 && (a.y > 0.0 || t.x + t.y > 0.6)));
}

fn hash(q: vec2<f32>) -> f32 {
  return fract(sin(dot(q, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

// smooth noise 0..1, one lump a unit
fn vn(q: vec2<f32>) -> f32 {
  let c = floor(q);
  let t = q - c;
  let u = t * t * (3.0 - 2.0 * t);
  return mix(mix(hash(c), hash(c + vec2<f32>(1.0, 0.0)), u.x), mix(hash(c + vec2<f32>(0.0, 1.0)), hash(c + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

fn stream_at(w: vec2<f32>) -> bool {
  let c = vec2<i32>(floor(w / p.x));
  if (c.x < 0 || c.y < 0 || c.x >= i32(p.z) || c.y >= i32(p.w)) { return false; }
  return textureLoad(cover_tex, c, 0).w == 1u;
}

fn oct_encode(v: vec3<f32>) -> vec2<f32> {
  let n = v / (abs(v.x) + abs(v.y) + abs(v.z));
  if (n.z >= 0.0) { return n.xy; }
  return (1.0 - abs(n.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), n.xy >= vec2<f32>(0.0));
}

struct Targets {
  @location(0) colour: vec4<f32>,
  @location(1) info: vec4<u32>,
  @builtin(frag_depth) depth: f32,
}

@fragment
fn fs(in: Out) -> Targets {
  let s = in.pos.xy;
  let sp = spacing();
  // down the ray four slices at a time, then back up slice by slice to the first solid one
  var h = ceil(p.y / 4.0) * 4.0;
  var hit = -1.0;
  var at = vec2<f32>(0.0);
  var hs = vec2<f32>(0.0);
  loop {
    if (h < 0.0) { break; }
    at = on_ground(s, h * sp);
    hs = heights(at);
    if (h < max(hs.x, hs.y)) { hit = h; break; }
    h -= 4.0;
  }
  if (hit >= 0.0) {
    for (var k = 1; k < 4; k++) {
      let up = hit + 1.0;
      let w = on_ground(s, up * sp);
      let q = heights(w);
      if (up < max(q.x, q.y)) { hit = up; at = w; hs = q; } else { break; }
    }
  }
  if (hit < 0.0) { discard; }
  let water = hit >= hs.x;
  // the cover of the cell here, its edges dithered so they do not follow the grid
  let jitter = (vec2<f32>(hash(floor(at)), hash(floor(at) + 17.0)) - 0.5) * p.x * 0.6;
  let cc = vec2<i32>(floor((at + jitter) / p.x));
  let cover = textureLoad(cover_tex, clamp(cc, vec2<i32>(0), vec2<i32>(i32(p.z) - 1, i32(p.w) - 1)), 0);
  var n = vec3<f32>(0.0, 0.0, 1.0);
  var ramp = cover.z;
  if (!water) {
    let gx = heights(at + vec2<f32>(1.0, 0.0)).x - heights(at - vec2<f32>(1.0, 0.0)).x;
    let gy = heights(at + vec2<f32>(0.0, 1.0)).x - heights(at - vec2<f32>(0.0, 1.0)).x;
    let top = hs.x - hit < 1.5;
    n = normalize(vec3<f32>(-gx * 0.5, -gy * 0.5, select(0.35, 1.0, top)));
    ramp = select(cover.y, cover.x, top);
  }
  // turned as the camera is, as the stacks' normals are
  let m = vec3<f32>(n.x * g.cam.z - n.y * g.cam.w, n.x * g.cam.w + n.y * g.cam.z, n.z);
  let e = clamp(oct_encode(m) * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
  let q = vec2<u32>(e * 254.0 + 0.5) + 1u;
  // a speckle of brighter and darker, as the painted ground has
  // painted ground (Heph's reference: calm colour in slow drifts, a fine grain, no speckle): big soft patches of
  // lighter and darker, smaller ones inside them, and only a breath of grain to feather their edges
  var bias_f = 128.0 + (vn(at / 47.0) - 0.5) * 46.0 + (vn(at / 13.0 + 9.0) - 0.5) * 22.0 + (hash(floor(at)) - 0.5) * 9.0;
  // Water moves: long ripples stretched along the flow and carried down it, darker where it is deep, white flecks
  // of sun riding the current and winking, foam where it meets the bank. A stream runs downhill; a lake drifts.
  let stream = !water && cover.w == 1u && hs.x - hit < 1.5;
  // a stream going over a riser falls: white water in streaks racing down the rock
  if (!water && cover.w == 1u && !stream) {
    ramp = cover.z;
    n = vec3<f32>(0.0, 0.0, 1.0);
    let w0 = floor(at);
    let across = w0.x * 0.8 + w0.y * 0.6;
    let down = hit + g.wind.w * 34.0;
    let f1 = vn(vec2<f32>(across / 1.7, down / 10.0));
    let f2 = vn(vec2<f32>(across / 0.9 + 5.0, down / 5.0));
    bias_f = 176.0 + (f1 * 0.6 + f2 * 0.4 - 0.5) * 170.0;
  }
  if (water || stream) {
    ramp = cover.z;
    n = vec3<f32>(0.0, 0.0, 1.0);
    let w0 = floor(at);
    let t = g.wind.w;
    var dir = normalize(vec2<f32>(0.8, 0.45));
    var speed = 4.0;
    if (stream) {
      let r = 9.0;
      let gd = vec2<f32>(heights(w0 + vec2<f32>(r, 0.0)).x - heights(w0 - vec2<f32>(r, 0.0)).x, heights(w0 + vec2<f32>(0.0, r)).x - heights(w0 - vec2<f32>(0.0, r)).x);
      if (length(gd) > 0.08) { dir = -normalize(gd); }
      speed = 20.0;
    }
    let u = dot(w0, dir) - t * speed;
    let v = dot(w0, vec2<f32>(-dir.y, dir.x));
    let n1 = vn(vec2<f32>(u / 10.0, v / 3.0));
    let n2 = vn(vec2<f32>(u / 4.0 + 31.0, v / 2.0 - t * 0.6));
    let nn = n1 * 0.6 + n2 * 0.4;
    let deep = select(0.2, clamp((hs.y - hs.x) / 7.0, 0.0, 1.0), water);
    bias_f = 120.0 + (nn - 0.5) * 84.0 - deep * 46.0;
    let fc = floor(vec2<f32>(u / 3.0, v / 2.0));
    let fh = hash(fc);
    if (fh > 0.88 && fract(fh * 37.0 + t * 0.9) < 0.4 && nn > 0.45) { bias_f = 255.0; }
    var bank = false;
    if (water) {
      bank = hs.y - hs.x < 0.2 + 0.7 * n2;
    } else {
      let e = 3.0 + 2.0 * n2;
      bank = !stream_at(w0 + vec2<f32>(e, 0.0)) || !stream_at(w0 - vec2<f32>(e, 0.0)) || !stream_at(w0 + vec2<f32>(0.0, e)) || !stream_at(w0 - vec2<f32>(0.0, e));
    }
    if (bank && n1 + n2 * 0.5 > 0.9) { bias_f = 255.0; }
    // under a fall the water boils white, thinning downstream
    if (stream) {
      let above = max(heights(w0 - dir * 5.0).x, heights(w0 - dir * 10.0).x) - hs.x;
      if (above > 3.0 && n2 + n1 * 0.4 > 0.42) { bias_f = 255.0; }
    }
  }
  let bias = u32(clamp(bias_f, 1.0, 255.0));
  var out: Targets;
  out.colour = vec4<f32>(textureLoad(ramps_tex, vec2<i32>(2, i32(ramp)), 0).rgb, 1.0);
  out.info = vec4<u32>(u32(hit) + 1u, OBJECT | TERRAIN | 1u, q.x | (q.y << 8u), ramp | (bias << 8u));
  out.depth = (hit * sp + 0.5) / DEPTH_RANGE;
  return out;
}
