// One picture pass for every output. Constants match `Params` in ../look.rs.
cbuffer P : register(b0) {
  float4 u, v;           // finished picture -> camera picture
  float4 toR, toG, toB;  // YUV -> RGB rows, offset in w
  float4 tone;           // brightness, contrast, saturation, temperature
  float4 taps;           // taps per side, tap spacing x, y
};
Texture2D<float> luma : register(t0);
Texture2D<float2> chroma : register(t1);
Texture2D picture : register(t0);
SamplerState smooth : register(s0);
struct V { float4 pos : SV_Position; float2 uv : TEXCOORD; };

V vs(uint i : SV_VertexID) {
  V o; o.uv = float2((i << 1) & 2, i & 2); o.pos = float4(o.uv * float2(2, -2) + float2(-1, 1), 0, 1); return o;
}
float3 camera(float2 uv) {
  float4 yuv = float4(luma.SampleLevel(smooth, uv, 0), chroma.SampleLevel(smooth, uv, 0), 1);
  return saturate(float3(dot(toR, yuv), dot(toG, yuv), dot(toB, yuv)));
}
float4 adjust(V i) : SV_Target {
  int n = (int)taps.x; float3 c = 0;
  [loop] for (int a = 0; a < n; a++) [loop] for (int b = 0; b < n; b++) {
    float2 q = i.uv + (float2(a, b) - (n - 1) * 0.5) * taps.yz; float3 p = float3(q, 1);
    c += camera(float2(dot(u.xyz, p), dot(v.xyz, p)));
  }
  c /= n * n;
  c *= float3(1 + tone.w, 1 + tone.w * 0.15, 1 - tone.w);
  c = (c * (1 + tone.x) - 0.5) * (1 + tone.y) + 0.5;
  float grey = dot(c, float3(0.2126, 0.7152, 0.0722));
  return float4(saturate(lerp(grey.xxx, c, 1 + tone.z)), 1);
}
// The webcam wants BT.709 brightness and color in separate planes.
float bright(float3 c) { return dot(c, float3(0.2126, 0.7152, 0.0722)); }
float webcamY(V i) : SV_Target { return (16 + 219 * bright(picture.Sample(smooth, i.uv).rgb)) / 255; }
float2 webcamUV(V i) : SV_Target { float3 c = picture.Sample(smooth, i.uv).rgb; return (128 + 224 * float2((c.b - bright(c)) / 1.8556, (c.r - bright(c)) / 1.5748)) / 255; }
// The backdrop of the preview: a wide blur from a small copy of the picture. Bright parts are held back the most, so text on it
// stays easy to read.
float4 glow(V i) : SV_Target {
  float3 c = 0; float all = 0;
  [loop] for (int a = -6; a <= 6; a++) [loop] for (int b = -6; b <= 6; b++) {
    float k = exp(-(a * a + b * b) / 14.0);
    c += k * picture.SampleLevel(smooth, i.uv + float2(a, b) * 0.045, 4).rgb; all += k;
  }
  c /= all; return float4(c * 0.3 / (bright(c) + 0.45), 1);
}
float4 show(V i) : SV_Target { return float4(picture.Sample(smooth, i.uv).rgb, 1); }
