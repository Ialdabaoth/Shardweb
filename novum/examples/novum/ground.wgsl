// nOvum's ground: the field's meadow (light.wgsl's meadow_at) repainted in a bright 16-bit palette.
fn novum_meadow(w: vec2<f32>) -> vec3<f32> {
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
      if (dw > -2.0 && n2 > 0.42) { return vec3<f32>(232.0, 248.0, 255.0); }
      if (d < 0.0) {
        if (speck > 0.9) { return vec3<f32>(214.0, 196.0, 150.0); }
        if (glint) { return vec3<f32>(255.0, 255.0, 255.0); }
        return select(vec3<f32>(96.0, 176.0, 210.0), vec3<f32>(120.0, 200.0, 226.0), n > 0.5);
      }
      if (glint) { return vec3<f32>(240.0, 252.0, 255.0); }
      if (n > 0.62) { return vec3<f32>(76.0, 156.0, 230.0); }
      if (n > 0.40) { return vec3<f32>(48.0, 116.0, 206.0); }
      return vec3<f32>(36.0, 84.0, 170.0);
    }
    if (dw < 2.5 && d >= 0.0) { return vec3<f32>(92.0, 70.0, 44.0); }   // a wet bank
  }
  if (d < 0.0) {
    if (speck > 0.985) { return vec3<f32>(250.0, 226.0, 168.0); }     // pebbles
    if (speck < 0.025) { return vec3<f32>(176.0, 120.0, 72.0); }
    if (d > -2.5) { return vec3<f32>(184.0, 128.0, 76.0); }          // darker toward the grass
    return vec3<f32>(224.0, 180.0, 116.0);
  }
  if (d < 2.0) { return vec3<f32>(40.0, 96.0, 40.0); }
  let dither = (speck - 0.5) * 0.09;
  if (bare + dither > 0.63) {
    if (speck > 0.93) { return vec3<f32>(214.0, 164.0, 100.0); }
    if (speck < 0.05) { return vec3<f32>(140.0, 92.0, 56.0); }
    let blotch = vnoise(w + vec2<f32>(57.0, 911.0), 19.0) + dither * 3.0;
    if (blotch > 0.66) { return vec3<f32>(120.0, 150.0, 60.0); }       // a little moss
    return select(vec3<f32>(176.0, 126.0, 76.0), vec3<f32>(192.0, 140.0, 84.0), bare + dither > 0.69);
  }
  if (bare + dither > 0.60) { return vec3<f32>(116.0, 150.0, 56.0); }  // thin grass round the bare patches
  let tone = n2 + (speck - 0.5) * 0.25;
  if (speck > 0.996) { return select(vec3<f32>(255.0, 236.0, 120.0), vec3<f32>(255.0, 255.0, 250.0), n2 > 0.5); }
  if (tone > 0.62) { return vec3<f32>(120.0, 192.0, 64.0); }
  if (tone > 0.38) { return vec3<f32>(84.0, 164.0, 56.0); }
  return vec3<f32>(60.0, 136.0, 52.0);
}


fn floor_colour(p: vec2<f32>) -> vec3<f32> {
  if (g.ground.x > 1.5) {
    let w = world_at(p);
    let past = max(max(-w.x, w.x - g.world.x), max(-w.y, w.y - g.world.y));
    if (past > (vnoise(w, 23.0) - 0.5) * 24.0) { return select(vec3<f32>(20.0, 52.0, 40.0), vec3<f32>(28.0, 66.0, 44.0), hash2(vec2<i32>(w)) > 0.6); }
    return novum_meadow(w);
  }
  return ground_at(p);
}
fn shade(p: vec2<f32>, colour: vec3<f32>, info: vec2<u32>) -> vec3<f32> { return colour; }
