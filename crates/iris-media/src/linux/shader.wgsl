// The same picture pass as ../windows/shader.hlsl, for Linux. Constants match `Params` in ../look.rs.
struct P {
  u: vec4f, v: vec4f,                // finished picture -> camera picture
  r: vec4f, g: vec4f, b: vec4f,      // YUV -> RGB rows, offset in w
  tone: vec4f,                       // brightness, contrast, saturation, temperature
  taps: vec4f,                       // taps per side, tap spacing x, y
}
@group(0) @binding(0) var smooth_: sampler;
@group(0) @binding(1) var picture: texture_2d<f32>; // the camera's brightness plane in `adjust`
@group(0) @binding(2) var chroma: texture_2d<f32>;
@group(0) @binding(3) var<uniform> p: P;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f }

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
  let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return V(vec4f(uv * vec2f(2, -2) + vec2f(-1, 1), 0, 1), uv);
}
fn camera(uv: vec2f) -> vec3f {
  let yuv = vec4f(textureSampleLevel(picture, smooth_, uv, 0.0).r, textureSampleLevel(chroma, smooth_, uv, 0.0).rg, 1.0);
  return saturate(vec3f(dot(p.r, yuv), dot(p.g, yuv), dot(p.b, yuv)));
}
@fragment fn adjust(i: V) -> @location(0) vec4f {
  let n = i32(p.taps.x);
  var c = vec3f(0);
  for (var a = 0; a < n; a++) { for (var b = 0; b < n; b++) {
    let q = vec3f(i.uv + (vec2f(f32(a), f32(b)) - f32(n - 1) * 0.5) * p.taps.yz, 1.0);
    c += camera(vec2f(dot(p.u.xyz, q), dot(p.v.xyz, q)));
  } }
  c /= f32(n * n);
  c *= vec3f(1.0 + p.tone.w, 1.0 + p.tone.w * 0.15, 1.0 - p.tone.w);
  c = (c * (1.0 + p.tone.x) - 0.5) * (1.0 + p.tone.y) + 0.5;
  let grey = dot(c, vec3f(0.2126, 0.7152, 0.0722));
  return vec4f(saturate(mix(vec3f(grey), c, 1.0 + p.tone.z)), 1.0);
}
// Video wants BT.709 brightness and color in separate planes.
fn bright(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
@fragment fn luma(i: V) -> @location(0) vec4f { return vec4f((16.0 + 219.0 * bright(textureSample(picture, smooth_, i.uv).rgb)) / 255.0); }
@fragment fn color(i: V) -> @location(0) vec4f {
  let c = textureSample(picture, smooth_, i.uv).rgb;
  return vec4f((128.0 + 224.0 * vec2f((c.b - bright(c)) / 1.8556, (c.r - bright(c)) / 1.5748)) / 255.0, 0.0, 0.0);
}
// The backdrop of the preview: a wide blur from a small copy of the picture. Bright parts are held back the most, so text on it
// stays easy to read.
@fragment fn glow(i: V) -> @location(0) vec4f {
  var c = vec3f(0); var all = 0.0;
  for (var a = -6; a <= 6; a++) { for (var b = -6; b <= 6; b++) {
    let k = exp(-f32(a * a + b * b) / 14.0);
    c += k * textureSampleLevel(picture, smooth_, i.uv + vec2f(f32(a), f32(b)) * 0.045, 4.0).rgb; all += k;
  } }
  c /= all;
  return vec4f(c * 0.3 / (bright(c) + 0.45), 1.0);
}
@fragment fn show(i: V) -> @location(0) vec4f { return vec4f(textureSample(picture, smooth_, i.uv).rgb, 1.0); }
