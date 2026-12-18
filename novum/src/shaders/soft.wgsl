// The diorama lens (Heph 2026-12-18): the finished low-res picture drawn `scale` times larger and softened, as a
// little model photographed close. Sharp in a band across the middle, the top and bottom of the frame falling out
// of focus (tilt-shift); bright things bloom; a touch more colour.
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

struct Out {
  @builtin(position) pos: vec4<f32>,
  @location(0) uv: vec2<f32>,
}

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> Out {
  let c = vec2<f32>(f32(i32(vi & 1u) * 2), f32(i32(vi >> 1u) * 2));
  var out: Out;
  out.pos = vec4<f32>(c * 2.0 - 1.0, 0.0, 1.0);
  out.uv = vec2<f32>(c.x, 1.0 - c.y);
  return out;
}

const SOFT: f32 = 0.28;     // px of softness everywhere, so pixels melt a little but stay pixels
const BLUR: f32 = 2.0;      // px of blur at the top and bottom edges
const BLOOM: f32 = 0.3;
const KNEE: f32 = 0.8;     // brightness above which a pixel blooms

fn tap(uv: vec2<f32>) -> vec3<f32> { return textureSampleLevel(picture, samp, uv, 0.0).rgb; }

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
  let dims = vec2<f32>(textureDimensions(picture));
  let px = 1.0 / dims;
  let away = abs(in.uv.y - 0.52);
  let r = SOFT + BLUR * smoothstep(0.27, 0.5, away);
  var c = tap(in.uv) * 0.2;
  var glow = vec3<f32>(0.0);
  for (var i = 0; i < 8; i++) {
    let a = f32(i) * 0.785398 + 0.3;
    let d = vec2<f32>(cos(a), sin(a));
    c += tap(in.uv + d * px * r) * 0.065 + tap(in.uv + d * px * r * 0.5) * 0.035;
    glow += max(tap(in.uv + d * px * 2.5) - KNEE, vec3<f32>(0.0)) + max(tap(in.uv + d * px * 5.5) - KNEE, vec3<f32>(0.0)) * 0.6;
  }
  glow = glow / 12.8 + max(c - KNEE, vec3<f32>(0.0)) * 0.5;
  c = c + glow * BLOOM * vec3<f32>(1.1, 1.0, 0.85) * 3.0;
  // a touch more colour, and a gentle shoulder so the bloom rolls off instead of clipping
  let l = dot(c, vec3<f32>(0.3, 0.59, 0.11));
  c = mix(vec3<f32>(l), c, 1.14);
  c = c / (1.0 + max(c - 0.9, vec3<f32>(0.0)) * 0.6);
  return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
