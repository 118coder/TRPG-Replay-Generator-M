/* Layer: feature (stage)
 * Responsibility: GLSL ES 3.00 fragment shader definitions (60 GPU modes: 11 legacy + 6 GPU-accelerated AE upgrades
 *                 + 43 cinematic/TRPG/anime/darkroom shaders) and deterministic Canvas2D software fallback.
 * Depends on: window.MW (MW.FilmColor.pixels for LUT software fallback).
 * Exposes: MW.Features.Stage.LensShaders = { MODES, VERTEX, FRAGMENT, FRAG_HEADER, FRAG_FOOTER, MODE_SNIPPETS, UNIFORMS, hexToVec3, packUniforms, software }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  const MODES = [
    'grade', 'lut', 'distort', 'sharpen', 'heat', 'ripple', 'crt', 'outline', 'halftone', 'dither', 'grain',
    'levels', 'tint', 'vignette', 'mosaic', 'chroma', 'turbulence',
    'glitch', 'halation', 'kuwahara', 'swirl', 'kaleido', 'prism', 'posterize', 'splittoning', 'tiltshift',
    'nightvision', 'thermal', 'bloomgpu',
    'radialblur', 'vhs', 'godrays', 'rainglass', 'crosshatch', 'oldfilm',
    'duotone', 'anaglyph', 'waterripple', 'hexmosaic', 'lightleak',
    'inkwash', 'caustics', 'orton', 'frosted', 'chromawave', 'sketchbook',
    'emboss', 'solarize', 'retropal', 'focuspulse',
    'watercolor', 'blueprint', 'neonedge', 'anamorphic', 'frostedge',
    'infrared', 'ledmatrix', 'filmweave', 'prismtunnel', 'comicink',
  ];

  const UNIFORMS = [
    'photo', 'palette', 'mode', 'size', 'center', 'strength', 'clock', 'freq', 'scale', 'angle', 'levels', 'side',
    'color1', 'color2', 'extra0', 'extra1',
  ];

  const VERTEX = `#version 300 es
void main(){
  vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}`;

    const FRAG_HEADER = `#version 300 es
precision highp float;
precision highp sampler3D;
uniform sampler2D photo;
uniform sampler3D palette;
uniform int mode;
uniform vec2 size, center;
uniform float strength, clock, freq, scale, angle, levels, side;
uniform vec3 color1, color2;
uniform vec4 extra0, extra1;
out vec4 pixel;

const vec2 DESIGN = vec2(1920.0, 1080.0);
const float PI = 3.14159265;
const float TAU = 6.28318530;

float hash12(vec2 p){
  vec3 q = fract(vec3(p.xyx) * 0.1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
float vnoise(vec2 p){
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = hash12(i);
  float b = hash12(i + vec2(1.0, 0.0));
  float c = hash12(i + vec2(0.0, 1.0));
  float d = hash12(i + vec2(1.0, 1.0));
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
float fbm(vec2 p){
  float v = 0.0, amp = 0.5;
  mat2 rot = mat2(0.8, 0.6, -0.6, 0.8);
  for(int i = 0; i < 4; i++){
    v += amp * vnoise(p);
    p = rot * p * 2.03 + vec2(17.1, 31.7);
    amp *= 0.5;
  }
  return v;
}
float luma(vec3 a){ return dot(a, vec3(0.2126, 0.7152, 0.0722)); }
vec4 sampleClamp(vec2 uv){ return texture(photo, clamp(uv, 0.0, 1.0)); }
vec3 spectrum(float t){
  return clamp(vec3(
    sin(t * TAU) * 0.5 + 0.5,
    sin((t + 0.333) * TAU) * 0.5 + 0.5,
    sin((t + 0.666) * TAU) * 0.5 + 0.5
  ), 0.0, 1.0);
}
vec3 thermalRamp(float t, float pal){
  t = clamp(t, 0.0, 1.0);
  if(pal > 1.5) return vec3(t);
  if(pal > 0.5){
    vec3 c0 = vec3(0.03, 0.02, 0.16);
    vec3 c1 = vec3(0.0, 0.45, 0.82);
    vec3 c2 = vec3(0.05, 0.88, 0.55);
    vec3 c3 = vec3(0.95, 0.92, 0.22);
    vec3 c4 = vec3(1.0, 0.28, 0.18);
    if(t < 0.25) return mix(c0, c1, t * 4.0);
    if(t < 0.50) return mix(c1, c2, (t - 0.25) * 4.0);
    if(t < 0.75) return mix(c2, c3, (t - 0.50) * 4.0);
    return mix(c3, c4, (t - 0.75) * 4.0);
  }
  vec3 c0 = vec3(0.02, 0.01, 0.08);
  vec3 c1 = vec3(0.28, 0.03, 0.48);
  vec3 c2 = vec3(0.84, 0.14, 0.18);
  vec3 c3 = vec3(0.98, 0.62, 0.08);
  vec3 c4 = vec3(1.0, 0.98, 0.86);
  if(t < 0.25) return mix(c0, c1, t * 4.0);
  if(t < 0.50) return mix(c1, c2, (t - 0.25) * 4.0);
  if(t < 0.75) return mix(c2, c3, (t - 0.50) * 4.0);
  return mix(c3, c4, (t - 0.75) * 4.0);
}

void main(){
  vec2 uv = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) / size;
  vec4 a = texture(photo, uv);
  vec2 xy = uv * DESIGN;
  vec2 v = (uv - center) * vec2(1.777778, 1.0);
  float r = length(v);
  vec2 delta = uv - center;
  vec3 c = a.rgb;

`;
  const FRAG_FOOTER = `
  }

  pixel = vec4(clamp(c, 0.0, 1.0), a.a);
}`;
  const MODE_GROUPS = [
    { cond: 'mode <= 1', modes: [0, 1], body: `    c = mix(c, texture(palette, (clamp(c, 0.0, 1.0) * (side - 1.0) + 0.5) / side).rgb, strength);
` },
    { cond: 'mode == 2', modes: [2], body: `    a = sampleClamp(center + delta * (1.0 - 0.43 * strength * r * r / (1.0 + r * r)));
    c = a.rgb;
` },
    { cond: 'mode == 3 || mode == 7', modes: [3, 7], body: `    vec2 u = vec2(scale, 0.0) / DESIGN;
    vec2 d = vec2(0.0, scale) / DESIGN;
    vec3 l = sampleClamp(uv - u).rgb, h = sampleClamp(uv + u).rgb;
    vec3 t = sampleClamp(uv - d).rgb, b = sampleClamp(uv + d).rgb;
    if(mode == 3){
      vec3 avg = (l + h + t + b) * 0.25;
      c = strength > 0.0 ? c + strength * 3.0 * (c - avg) : mix(c, avg, -strength);
    }else{
      float edge = length(vec2(luma(l - h), luma(t - b)));
      c = mix(c, vec3(1.0 - smoothstep(0.03, 0.34, edge)), strength);
    }
` },
    { cond: 'mode == 4', modes: [4], body: `    vec2 w = xy / max(8.0, scale);
    vec2 d = vec2(sin(w.y + clock * 3.0 + sin(w.x)), cos(w.x * 1.35 - clock * 2.0 + sin(w.y + clock)));
    a = sampleClamp(uv + strength * d * vec2(17.0, 7.0) / DESIGN);
    c = a.rgb;
` },
    { cond: 'mode == 5', modes: [5], body: `    a = sampleClamp(uv + (delta / max(0.001, r)) * (0.025 * strength * sin(r * freq - clock * TAU) / (1.0 + r)));
    c = a.rgb;
` },
    { cond: 'mode == 6', modes: [6], body: `    vec2 p = uv - 0.5;
    vec2 q = uv + strength * p * dot(p, p) * 0.22;
    vec4 t = sampleClamp(q);
    float mask = float(all(lessThan(abs(q - 0.5), vec2(0.5))));
    float scan = 0.89 + 0.11 * sin(xy.y * 1.65 + clock * 3.0) + 0.10 * (hash12(floor(xy) + floor(clock * 24.0)) - 0.5) - dot(p, p) * 0.78;
    float phosphor = 0.94 + 0.06 * sin(xy.x * 2.094);
    vec3 grille = vec3(
      0.94 + 0.06 * cos(xy.x * 2.094),
      phosphor,
      0.94 + 0.06 * cos(xy.x * 2.094 - 2.094)
    );
    c = mix(c, clamp(t.rgb * scan * grille, 0.0, 1.0) * mask, strength);
    a.a = mix(a.a, t.a, strength);
` },
    { cond: 'mode == 8', modes: [8], body: `    vec2 q = mat2(cos(angle), sin(angle), -sin(angle), cos(angle)) * xy / max(1.0, scale);
    float d = length(fract(q) - 0.5);
    float radius = 0.67 * sqrt(max(0.0, 1.0 - luma(c)));
    c = mix(c, vec3(0.05, 0.055, 0.105) + vec3(0.95, 0.92, 0.82) * smoothstep(radius - 0.04, radius + 0.04, d), strength);
` },
    { cond: 'mode == 9', modes: [9], body: `    ivec2 q = ivec2(floor(xy / max(1.0, scale))) % 4;
    const float bayer[16] = float[16](0.0,8.0,2.0,10.0,12.0,4.0,14.0,6.0,3.0,11.0,1.0,9.0,15.0,7.0,13.0,5.0);
    float lv = max(1.0, levels - 1.0);
    c = mix(c, floor(c * lv + bayer[q.x + 4 * q.y] / 16.0) / lv, strength);
` },
    { cond: 'mode == 10', modes: [10], body: `    c += strength * (hash12(floor(xy / max(1.0, scale)) + floor(clock * 30.0)) - 0.5) * 0.5;
` },
    { cond: 'mode == 11', modes: [11], body: `    // levels: extra0 = (black, white, gamma, 0)
    float lo = min(extra0.x, extra0.y - 0.01);
    float span = max(0.01, extra0.y - lo);
    float invG = 1.0 / max(0.2, extra0.z);
    vec3 mapped = pow(clamp((c - lo) / span, 0.0001, 1.0), vec3(invG));
    c = mix(c, mapped, strength);
` },
    { cond: 'mode == 12', modes: [12], body: `    // tint: color1=shadow, color2=highlight
    float lum = luma(c);
    c = mix(c, mix(color1, color2, lum), strength);
` },
    { cond: 'mode == 13', modes: [13], body: `    // vignette: extra0 = (radius, feather, roundness, 0)
    vec2 dv = (uv - center) * vec2(1.0, (1.0 / 1.777778) * max(0.3, extra0.z));
    float d = length(dv) * 2.0;
    float r0 = max(0.05, extra0.x);
    float r1 = r0 + max(0.05, extra0.y);
    float vig = smoothstep(r0, r1, d);
    c = mix(c, color1, vig * clamp(strength, 0.0, 1.0));
` },
    { cond: 'mode == 14', modes: [14], body: `    // mosaic: extra0.x = block px
    float blk = max(2.0, extra0.x);
    vec2 stepUv = vec2(blk) / DESIGN;
    vec2 q = (floor(uv / stepUv) + 0.5) * stepUv;
    vec4 m = sampleClamp(q);
    c = mix(c, m.rgb, strength);
    a.a = mix(a.a, m.a, strength);
` },
    { cond: 'mode == 15', modes: [15], body: `    // chroma: extra0.x = distance px, extra1.x = radial flag (1=radial)
    float dist = extra0.x * strength;
    vec2 off = extra1.x > 0.5
      ? delta * (dist * 0.0032 * (0.4 + r * 1.4))
      : vec2(cos(angle), sin(angle)) * (dist / DESIGN);
    vec4 cr = sampleClamp(uv - off);
    vec4 cg = a;
    vec4 cb = sampleClamp(uv + off);
    c = vec3(cr.r, cg.g, cb.b);
    a.a = clamp(max(max(cr.a, cb.a), cg.a), 0.0, 1.0);
` },
    { cond: 'mode == 16', modes: [16], body: `    // turbulence: 2D FBM organic warp
    vec2 p = xy / max(12.0, scale) + vec2(clock * 0.65, -clock * 0.42);
    vec2 n = vec2(fbm(p) - 0.5, fbm(p + vec2(5.2, 1.3)) - 0.5);
    a = sampleClamp(uv + n * (strength * 96.0) / DESIGN);
    c = a.rgb;
` },
    { cond: 'mode == 17', modes: [17], body: `    // glitch: extra0 = (splitPx, sliceDensity, 0, 0)
    float frameT = floor(clock * 14.0);
    float bandH = max(4.0, scale);
    float band = floor(xy.y / bandH);
    float h1 = hash12(vec2(band, frameT));
    float trigger = smoothstep(0.66 - strength * 0.25, 0.92, h1);
    float shiftX = (hash12(vec2(band + 13.7, frameT)) - 0.5) * 0.14 * strength * trigger;
    float fineBand = floor(xy.y / max(2.0, bandH * 0.25));
    float fineShift = (hash12(vec2(fineBand, frameT + 7.0)) - 0.5) * 0.03 * strength * step(0.84, hash12(vec2(fineBand, frameT + 3.0)));
    vec2 guv = vec2(uv.x + shiftX + fineShift, uv.y);
    float rgbSplit = (extra0.x / DESIGN.x) * strength * (0.45 + trigger * 1.4);
    vec4 gr = sampleClamp(guv + vec2(rgbSplit, 0.0));
    vec4 gg = sampleClamp(guv);
    vec4 gb = sampleClamp(guv - vec2(rgbSplit, 0.0));
    vec3 gc = vec3(gr.r, gg.g, gb.b);
    float scan = 0.92 + 0.08 * sin(xy.y * 1.9 + clock * 9.0);
    float bar = step(0.955, hash12(vec2(floor(xy.y / 6.0), frameT))) * 0.28 * strength;
    gc = gc * scan + color1 * bar;
    c = mix(c, gc, clamp(strength, 0.0, 1.0));
    a.a = max(max(gr.a, gb.a), gg.a);
` },
    { cond: 'mode == 18', modes: [18], body: `    // halation: film highlight warm red-orange halo (alpha-weighted so transparent sprites glow softly)
    float thr = extra0.x;
    float rad = max(2.0, extra0.y);
    vec3 glowSum = vec3(0.0);
    float wSum = 0.0;
    for(int ring = 1; ring <= 3; ring++){
      float rf = float(ring) / 3.0;
      float weight = (1.15 - rf * 0.72);
      for(int k = 0; k < 8; k++){
        float ang = (float(k) + float(ring) * 0.5) * (TAU / 8.0);
        vec2 off = vec2(cos(ang), sin(ang)) * (rad * rf) / DESIGN;
        vec4 s = sampleClamp(uv + off);
        float hi = smoothstep(thr, min(1.0, thr + 0.35), luma(s.rgb)) * s.a;
        glowSum += s.rgb * hi * weight;
        wSum += weight;
      }
    }
    vec3 halo = clamp((glowSum / max(0.001, wSum)) * color1 * (strength * 2.4), 0.0, 1.0);
    float haloA = max(halo.r, max(halo.g, halo.b)) * 0.85;
    if(a.a < 0.002){
      c = haloA > 0.001 ? clamp(halo / max(haloA, 0.001), 0.0, 1.0) : vec3(0.0);
      a.a = clamp(haloA, 0.0, 1.0);
    }else{
      c = 1.0 - (1.0 - c) * (1.0 - halo);
      a.a = clamp(max(a.a, haloA), 0.0, 1.0);
    }
` },
    { cond: 'mode == 19', modes: [19], body: `    // kuwahara: 4-quadrant painterly filter (alpha-weighted to avoid black fringes on cutout layers)
    int R = int(clamp(round(extra0.x), 1.0, 5.0));
    vec2 px = vec2(max(1.0, scale)) / DESIGN;
    vec3 m0 = vec3(0.0), m1 = vec3(0.0), m2 = vec3(0.0), m3 = vec3(0.0);
    vec3 s0 = vec3(0.0), s1 = vec3(0.0), s2 = vec3(0.0), s3 = vec3(0.0);
    float w0 = 0.0, w1 = 0.0, w2 = 0.0, w3 = 0.0;
    for(int dy = -5; dy <= 5; dy++){
      if(abs(dy) > R) continue;
      for(int dx = -5; dx <= 5; dx++){
        if(abs(dx) > R) continue;
        vec4 sp = sampleClamp(uv + vec2(float(dx), float(dy)) * px);
        float wa = sp.a;
        vec3 col = sp.rgb * wa;
        vec3 col2 = (sp.rgb * sp.rgb) * wa;
        if(dx <= 0 && dy <= 0){ m0 += col; s0 += col2; w0 += wa; }
        if(dx >= 0 && dy <= 0){ m1 += col; s1 += col2; w1 += wa; }
        if(dx <= 0 && dy >= 0){ m2 += col; s2 += col2; w2 += wa; }
        if(dx >= 0 && dy >= 0){ m3 += col; s3 += col2; w3 += wa; }
      }
    }
    vec3 best = c;
    float minS = 1e9;
    if(w0 > 0.001){ m0 /= w0; float e0 = dot(abs(s0 / w0 - m0 * m0), vec3(1.0)); if(e0 < minS){ minS = e0; best = m0; } }
    if(w1 > 0.001){ m1 /= w1; float e1 = dot(abs(s1 / w1 - m1 * m1), vec3(1.0)); if(e1 < minS){ minS = e1; best = m1; } }
    if(w2 > 0.001){ m2 /= w2; float e2 = dot(abs(s2 / w2 - m2 * m2), vec3(1.0)); if(e2 < minS){ minS = e2; best = m2; } }
    if(w3 > 0.001){ m3 /= w3; float e3 = dot(abs(s3 / w3 - m3 * m3), vec3(1.0)); if(e3 < minS){ best = m3; } }
    c = mix(c, best, strength);
` },
    { cond: 'mode == 20', modes: [20], body: `    // swirl: extra0.x = radius
    float rad = max(0.05, extra0.x);
    vec2 dv = (uv - center) * vec2(1.777778, 1.0);
    float d = length(dv);
    if(d < rad){
      float pct = (rad - d) / rad;
      float theta = pct * pct * (angle + sin(clock * 1.4) * 0.15) * strength;
      float sn = sin(theta), cs = cos(theta);
      dv = vec2(dv.x * cs - dv.y * sn, dv.x * sn + dv.y * cs);
      a = sampleClamp(center + dv * vec2(1.0 / 1.777778, 1.0));
      c = a.rgb;
    }
` },
    { cond: 'mode == 21', modes: [21], body: `    // kaleido: extra0.x = segments
    float segs = max(3.0, floor(extra0.x + 0.5));
    vec2 dv = (uv - center) * vec2(1.777778, 1.0);
    float d = length(dv);
    float ang = (d > 0.0001 ? atan(dv.y, dv.x) : 0.0) + angle + clock * 0.35;
    float sector = TAU / segs;
    ang = mod(ang, sector);
    if(ang > sector * 0.5) ang = sector - ang;
    vec2 kuv = center + vec2(cos(ang), sin(ang)) * d * vec2(1.0 / 1.777778, 1.0);
    vec4 kcol = sampleClamp(kuv);
    c = mix(c, kcol.rgb, strength);
    a.a = mix(a.a, kcol.a, strength);
` },
    { cond: 'mode == 22', modes: [22], body: `    // prism: 6-band spectral radial dispersion (alpha-weighted for clean cutout edges)
    vec2 dir = r > 0.0001 ? normalize(delta) : vec2(cos(angle), sin(angle));
    vec2 baseDir = mix(vec2(cos(angle), sin(angle)), dir, 0.72);
    vec2 stepV = baseDir * (extra0.x * strength * (0.35 + r * 1.25)) / DESIGN;
    vec3 acc = vec3(0.0);
    vec3 norm = vec3(0.0);
    float aSum = 0.0;
    for(int i = 0; i < 6; i++){
      float fi = float(i) / 5.0;
      vec3 sp = spectrum(fi * 0.8 + clock * 0.04);
      vec4 s = sampleClamp(uv + stepV * (fi - 0.5) * 2.0);
      acc += s.rgb * s.a * sp;
      norm += s.a * sp;
      aSum += s.a;
    }
    vec3 dispersed = vec3(
      norm.r > 0.001 ? acc.r / norm.r : c.r,
      norm.g > 0.001 ? acc.g / norm.g : c.g,
      norm.b > 0.001 ? acc.b / norm.b : c.b
    );
    c = mix(c, dispersed, strength);
    a.a = mix(a.a, aSum / 6.0, strength);
` },
    { cond: 'mode == 23', modes: [23], body: `    // posterize + manga ink edge: extra0.x = edge amount, color1 = ink
    float lv = max(2.0, floor(levels + 0.5));
    float lum = luma(c);
    float qLum = floor(lum * lv) / (lv - 1.0);
    vec3 quant = floor(c * lv) / (lv - 1.0);
    vec3 comic = mix(quant, c * (qLum / max(0.02, lum)), 0.35);
    if(extra0.x > 0.01){
      vec2 u = vec2(max(1.0, scale), 0.0) / DESIGN;
      vec2 d = vec2(0.0, max(1.0, scale)) / DESIGN;
      float e = length(vec2(
        luma(sampleClamp(uv - u).rgb - sampleClamp(uv + u).rgb),
        luma(sampleClamp(uv - d).rgb - sampleClamp(uv + d).rgb)
      ));
      float inkMask = smoothstep(0.08, 0.28, e) * extra0.x;
      comic = mix(comic, color1, inkMask);
    }
    c = mix(c, comic, strength);
` },
    { cond: 'mode == 24', modes: [24], body: `    // splittoning: color1=shadow, color2=highlight, extra0=(balance, contrast, 0, 0)
    float lum = clamp(luma(c) + extra0.x * 0.35, 0.0, 1.0);
    float sh = 1.0 - smoothstep(0.0, 0.62, lum);
    float hi = smoothstep(0.38, 1.0, lum);
    vec3 toned = c;
    toned = mix(toned, mix(toned, color1 * (0.45 + lum * 1.15), 0.65), sh);
    toned = mix(toned, mix(toned, color2 * (0.35 + lum * 0.95), 0.65), hi);
    toned = (toned - 0.5) * (1.0 + extra0.y) + 0.5;
    c = mix(c, clamp(toned, 0.0, 1.0), strength);
` },
    { cond: 'mode == 25', modes: [25], body: `    // tiltshift: miniature DOF band (extra0 = focusWidth, radius, satBoost, 0)
    vec2 p = uv - center;
    float cs = cos(angle), sn = sin(angle);
    float dist = abs(-p.x * sn + p.y * cs);
    float blurK = smoothstep(extra0.x * 0.5, extra0.x * 0.5 + 0.24, dist);
    float rad = extra0.y * blurK * strength;
    vec3 col = c;
    if(rad > 0.3){
      vec3 sum = c * (2.0 * a.a);
      float w = 2.0 * a.a;
      float aAcc = 2.0 * a.a;
      for(int k = 0; k < 12; k++){
        float ang = float(k) * (TAU / 12.0);
        float rf = (k % 2 == 0) ? 1.0 : 0.55;
        vec4 s = sampleClamp(uv + vec2(cos(ang), sin(ang)) * rad * rf / DESIGN);
        sum += s.rgb * s.a;
        w += s.a;
        aAcc += s.a;
      }
      col = w > 0.001 ? sum / w : c;
      a.a = mix(a.a, aAcc / 14.0, strength * blurK);
    }
    float y = luma(col);
    col = mix(vec3(y), col, 1.0 + extra0.z * strength * 0.65);
    c = mix(c, col, strength);
` },
    { cond: 'mode == 26', modes: [26], body: `    // nightvision: extra0 = (grain, vignette, modeFlag, 0)
    float lum = clamp(pow(max(luma(c), 0.0001), 0.72) * 1.28, 0.0, 1.0);
    float scan = 0.88 + 0.12 * sin(xy.y * 2.1 + clock * 8.0);
    float n = (hash12(floor(xy / 2.0) + floor(clock * 24.0)) - 0.5) * 0.28 * extra0.x;
    vec3 phos = extra0.z > 1.5 ? vec3(0.45, 0.86, 1.0) : (extra0.z > 0.5 ? vec3(1.0, 0.78, 0.28) : vec3(0.35, 1.0, 0.42));
    vec3 nv = (lum + n) * phos * scan;
    vec2 dv = (uv - 0.5) * vec2(1.45, 1.0);
    float optic = 1.0 - smoothstep(0.48, 0.78, length(dv)) * extra0.y;
    nv *= optic;
    c = mix(c, clamp(nv, 0.0, 1.0), strength);
` },
    { cond: 'mode == 27', modes: [27], body: `    // thermal: extra0 = (contrast, palFlag, 0, 0)
    float lum = clamp((luma(c) - 0.5) * extra0.x + 0.5, 0.0, 1.0);
    c = mix(c, thermalRamp(lum, extra0.y), strength);
` },
    { cond: 'mode == 28', modes: [28], body: `    // bloomgpu: smooth multi-ring highlight bloom (alpha-weighted for soft glow around cutout layers)
    float thr = extra0.x;
    float rad = max(4.0, extra0.y);
    vec3 acc = vec3(0.0);
    float wSum = 0.0;
    for(int ring = 1; ring <= 3; ring++){
      float rf = float(ring) / 3.0;
      float w = exp(-rf * rf * 1.35);
      for(int k = 0; k < 10; k++){
        float ang = (float(k) + float(ring) * 0.37) * (TAU / 10.0);
        vec4 s = sampleClamp(uv + vec2(cos(ang), sin(ang)) * rad * rf / DESIGN);
        float lum = luma(s.rgb);
        float knee = smoothstep(thr - 0.12, thr + 0.28, lum) * s.a;
        acc += s.rgb * knee * w;
        wSum += w;
      }
    }
    vec3 bloom = clamp((acc / max(0.001, wSum)) * color1 * (strength * 2.2), 0.0, 1.0);
    float bloomA = max(bloom.r, max(bloom.g, bloom.b)) * 0.85;
    if(a.a < 0.002){
      c = bloomA > 0.001 ? clamp(bloom / max(bloomA, 0.001), 0.0, 1.0) : vec3(0.0);
      a.a = clamp(bloomA, 0.0, 1.0);
    }else{
      c = 1.0 - (1.0 - c) * (1.0 - bloom);
      a.a = clamp(max(a.a, bloomA), 0.0, 1.0);
    }
` },
    { cond: 'mode == 29', modes: [29], body: `    // radialblur: zoom/impact radial blur radiating from center (extra0 = spread)
    vec2 dir = uv - center;
    float dist = length(dir);
    float spread = extra0.x * strength * (0.008 + dist * 0.032);
    float jitter = hash12(xy) * 0.04;
    vec3 acc = c * (2.0 * a.a);
    float wSum = 2.0 * a.a;
    float aSum = 2.0 * a.a;
    for(int k = 1; k <= 14; k++){
      float f = (float(k) / 14.0) + jitter;
      float w = 1.15 - float(k) / 14.0 * 0.65;
      vec4 s = sampleClamp(uv - dir * (f * spread * 14.0));
      acc += s.rgb * s.a * w;
      wSum += s.a * w;
      aSum += s.a * w;
    }
    vec3 blurred = wSum > 0.001 ? acc / wSum : c;
    c = mix(c, blurred, strength);
    a.a = mix(a.a, aSum / 11.5, strength);
` },
    { cond: 'mode == 30', modes: [30], body: `    // vhs: analog tape wobble, tracking bar, chroma smear & scanlines (extra0 = wobble, noise, 0, 0)
    float tFrame = floor(clock * 18.0);
    float bandY = floor(xy.y / 14.0);
    float wave = (sin(xy.y * 0.032 + clock * 4.5) * 0.5 + (hash12(vec2(bandY, tFrame)) - 0.5) * 0.8) * extra0.x * 0.0012 * strength;
    float barPos = fract(clock * 0.14);
    float bar = smoothstep(0.055, 0.0, abs(uv.y - barPos));
    float barShift = bar * (hash12(vec2(xy.y, tFrame)) - 0.5) * 0.055 * strength;
    vec2 vuv = vec2(uv.x + wave + barShift, uv.y);
    float bleed = (0.0045 + bar * 0.011) * strength;
    vec4 sr = sampleClamp(vuv + vec2(bleed, 0.0));
    vec4 sg = sampleClamp(vuv);
    vec4 sb = sampleClamp(vuv - vec2(bleed * 1.35, 0.0));
    float lumG = luma(sg.rgb);
    vec3 vc = vec3(mix(lumG, sr.r, 0.85), sg.g * 0.98, mix(lumG, sb.b, 0.9));
    float snow = (hash12(floor(xy / vec2(2.0, 1.0)) + vec2(clock * 91.0, tFrame)) - 0.5) * (0.14 + bar * 0.55) * extra0.y * strength;
    float scan = 0.92 + 0.08 * sin(xy.y * 2.3 + clock * 6.0);
    vc = (vc + vec3(snow)) * scan;
    c = mix(c, vc, clamp(strength, 0.0, 1.0));
    a.a = max(max(sr.a, sb.a), sg.a);
` },
    { cond: 'mode == 31', modes: [31], body: `    // godrays: dithered 24-step volumetric light shafts radiating from center (no banding)
    vec2 rayVec = center - uv;
    float rayLen = length(rayVec);
    vec2 deltaRay = (rayVec / 24.0) * min(1.35, extra0.y * 1.1);
    float dither = hash12(xy + floor(clock * 2.0) * 13.7);
    vec2 sampleUv = uv + deltaRay * dither;
    float decay = clamp(extra0.x, 0.78, 0.99);
    float thr = extra0.z;
    float illum = 1.0;
    vec3 shaft = vec3(0.0);
    float wSum = 0.0;
    for(int k = 0; k < 24; k++){
      sampleUv += deltaRay;
      vec4 s = sampleClamp(sampleUv);
      float lum = smoothstep(thr, min(1.0, thr + 0.35), luma(s.rgb)) * s.a;
      shaft += s.rgb * lum * illum;
      wSum += illum;
      illum *= decay;
    }
    float falloff = smoothstep(1.25, 0.05, rayLen);
    vec3 ray = clamp((shaft / max(0.001, wSum)) * color1 * (strength * 2.35 * (0.45 + 0.55 * falloff)), 0.0, 1.0);
    float rayA = max(ray.r, max(ray.g, ray.b)) * 0.82;
    if(a.a < 0.002){
      c = rayA > 0.001 ? clamp(ray / max(rayA, 0.001), 0.0, 1.0) : vec3(0.0);
      a.a = clamp(rayA, 0.0, 1.0);
    }else{
      c = 1.0 - (1.0 - c) * (1.0 - ray);
      a.a = clamp(max(a.a, rayA), 0.0, 1.0);
    }
` },
    { cond: 'mode == 32', modes: [32], body: `    // rainglass: two-layer organic teardrop rain & streaks across lens (extra0 = density, blurAmt)
    vec2 refractTot = vec2(0.0);
    float dropTot = 0.0;
    float specTot = 0.0;
    for(int layer = 0; layer < 2; layer++){
      float scL = layer == 0 ? 1.0 : 1.73;
      vec2 cellScale = vec2(max(5.0, extra0.x * 13.0 * scL), max(3.0, extra0.x * 6.5 * scL));
      vec2 gv = uv * cellScale + vec2(float(layer) * 4.7, float(layer) * 2.3);
      vec2 id = floor(gv);
      vec2 f = fract(gv) - 0.5;
      float seed = hash12(id + float(layer) * 31.1);
      if(seed < 0.28) continue;
      float spd = (0.28 + seed * 0.55) / scL;
      float tRaw = clock * spd * 0.28 + seed * 9.73;
      float yOff = fract(tRaw) - 0.5;
      float wob = sin(yOff * 9.0 + seed * 17.0) * 0.06 * sin(yOff * 3.14);
      float xOff = (hash12(id + 13.7) - 0.5) * 0.68 + wob;
      vec2 dp = f - vec2(xOff, yOff);
      float rSize = (0.09 + 0.075 * hash12(id + 5.9)) * (layer == 0 ? 1.0 : 0.85);
      // Teardrop pinch slightly wider at bottom
      float shapeY = dp.y < 0.0 ? 0.62 : 0.88;
      float dropR = length(dp * vec2(1.0, shapeY));
      float dMask = smoothstep(rSize, rSize * 0.22, dropR);
      float trail = smoothstep(rSize * 0.36, 0.0, abs(f.x - xOff)) * smoothstep(0.0, 0.08, f.y - yOff) * smoothstep(0.46, 0.08, f.y - yOff) * 0.38;
      refractTot += dp * (dMask * 0.48 + trail * 0.14);
      dropTot = max(dropTot, dMask + trail * 0.6);
      float topSpec = smoothstep(rSize * 0.45, 0.0, length((dp - vec2(-rSize * 0.28, -rSize * 0.32)) * vec2(1.0, 1.3))) * dMask;
      specTot = max(specTot, topSpec * 0.42 + dMask * smoothstep(rSize * 0.95, rSize * 0.65, dropR) * 0.10);
    }
    vec2 refractOff = refractTot * strength;
    float frost = extra0.y * strength * (1.0 - clamp(dropTot, 0.0, 1.0)) * 0.0065;
    vec4 baseSample = sampleClamp(uv - refractOff);
    if(frost > 0.0005){
      vec4 b1 = sampleClamp(uv + vec2(frost, 0.0));
      vec4 b2 = sampleClamp(uv - vec2(frost, 0.0));
      vec4 b3 = sampleClamp(uv + vec2(0.0, frost * 1.4));
      vec4 b4 = sampleClamp(uv - vec2(0.0, frost * 1.4));
      baseSample = (baseSample * 2.0 + b1 + b2 + b3 + b4) / 6.0;
    }
    c = mix(c, clamp(baseSample.rgb + vec3(specTot * strength), 0.0, 1.0), clamp(strength, 0.0, 1.0));
    a.a = mix(a.a, baseSample.a, strength);
` },
    { cond: 'mode == 33', modes: [33], body: `    // crosshatch: anti-moiré hand-drawn ink hatching & contour lines (color1=ink, color2=paper)
    float lum = luma(c);
    float sp = max(9.0, scale * 7.2);
    float jit = (hash12(floor(xy / 12.0)) - 0.5) * 0.14;
    float h1 = abs(fract((xy.x * 0.94 + xy.y * 0.94) / sp + jit) - 0.5);
    float h2 = abs(fract((xy.x * 0.92 - xy.y * 0.96) / sp - jit) - 0.5);
    float h3 = abs(fract((xy.y * 1.08 + xy.x * 0.24) / (sp * 1.07)) - 0.5);
    float ink = 0.0;
    if(lum < 0.72) ink = max(ink, smoothstep(0.15, 0.04, h1) * smoothstep(0.76, 0.52, lum) * 0.58);
    if(lum < 0.46) ink = max(ink, smoothstep(0.16, 0.04, h2) * smoothstep(0.50, 0.28, lum) * 0.74);
    if(lum < 0.24) ink = max(ink, smoothstep(0.18, 0.04, h3) * smoothstep(0.28, 0.10, lum) * 0.88);
    vec2 ux = vec2(max(1.2, scale), 0.0) / DESIGN;
    vec2 uy = vec2(0.0, max(1.2, scale)) / DESIGN;
    float edge = length(vec2(
      luma(sampleClamp(uv - ux).rgb - sampleClamp(uv + ux).rgb),
      luma(sampleClamp(uv - uy).rgb - sampleClamp(uv + uy).rgb)
    ));
    ink = max(ink, smoothstep(0.05, 0.20, edge) * extra0.x);
    vec3 paper = mix(color2, c * 0.36 + color2 * 0.64, 0.45);
    c = mix(c, mix(paper, color1, clamp(ink, 0.0, 1.0)), strength);
` },
    { cond: 'mode == 34', modes: [34], body: `    // oldfilm: gate weave, flicker, sepia roll & vertical scratches (extra0 = scratches, flicker, 0, 0)
    float ft = floor(clock * 16.0);
    vec2 weave = vec2((hash12(vec2(ft, 1.7)) - 0.5) * 0.004, (hash12(vec2(ft, 9.3)) - 0.5) * 0.005) * strength;
    vec4 s = sampleClamp(uv + weave);
    float lum = luma(s.rgb);
    vec3 sepia = mix(s.rgb, vec3(lum * 1.08, lum * 0.94, lum * 0.74), 0.72);
    float flick = 1.0 + (hash12(vec2(ft, 4.1)) - 0.5) * 0.22 * extra0.y * strength;
    float scX = hash12(vec2(ft * 0.37, 2.9));
    float sc = smoothstep(0.0022, 0.0, abs(uv.x - scX)) * step(0.45, hash12(vec2(ft, 6.2))) * extra0.x;
    float sc2X = hash12(vec2(floor(clock * 9.0), 8.4));
    float sc2 = smoothstep(0.0014, 0.0, abs(uv.x - sc2X)) * step(0.55, hash12(vec2(ft, 11.1))) * extra0.x;
    float speck = step(0.9965, hash12(floor(xy / 3.0) + vec2(ft * 13.0, ft * 5.0))) * extra0.x;
    float vig = 1.0 - smoothstep(0.45, 0.98, length((uv - 0.5) * vec2(1.25, 1.0))) * 0.55;
    vec3 fc = sepia * flick * vig + vec3(0.88, 0.82, 0.68) * (sc + sc2) * 0.55 - vec3(speck * 0.65);
    c = mix(c, clamp(fc, 0.0, 1.0), strength);
    a.a = s.a;
` },
    { cond: 'mode == 35', modes: [35], body: `    // duotone: graphic-novel dual-tone ramp (color1=shadow, color2=highlight, extra0.x=contrast)
    float lum = clamp((luma(c) - 0.5) * extra0.x + 0.5, 0.0, 1.0);
    vec3 dt = mix(color1, color2, smoothstep(0.02, 0.98, lum));
    c = mix(c, dt, strength);
` },
    { cond: 'mode == 36', modes: [36], body: `    // anaglyph: cinema red-cyan stereogram offset split (alpha-aware for transparent layers)
    vec2 dir = vec2(cos(angle), sin(angle));
    vec2 off = dir * (extra0.x * strength) / DESIGN;
    vec4 sL = sampleClamp(uv - off);
    vec4 sR = sampleClamp(uv + off);
    vec3 ana = vec3(
      dot(sL.rgb, vec3(0.299, 0.587, 0.114)),
      dot(sR.rgb, vec3(0.0, 0.82, 0.18)),
      dot(sR.rgb, vec3(0.0, 0.18, 0.82))
    );
    float maxA = max(a.a, max(sL.a, sR.a));
    if(a.a < 0.002){
      c = maxA > 0.001 ? clamp(vec3(sL.r * sL.a, sR.g * sR.a, sR.b * sR.a) / maxA, 0.0, 1.0) : vec3(0.0);
      a.a = maxA * strength;
    }else{
      c = mix(c, ana, strength);
      a.a = mix(a.a, maxA, strength);
    }
` },
    { cond: 'mode == 37', modes: [37], body: `    // waterripple: animated concentric radial ripple distortion (extra0 = decay, speed)
    vec2 dvec = (uv - center) * vec2(1.777778, 1.0);
    float dist = length(dvec);
    float wave = sin(dist * freq - clock * extra0.y * 5.0) * exp(-dist * max(0.1, extra0.x));
    vec2 dir = dist > 0.0005 ? (dvec / dist) * vec2(1.0 / 1.777778, 1.0) : vec2(0.0);
    vec2 ruv = uv + dir * (wave * 0.022 * strength);
    vec4 rs = sampleClamp(ruv);
    float sheen = max(0.0, wave) * 0.14 * strength * rs.a;
    c = clamp(rs.rgb + vec3(sheen), 0.0, 1.0);
    a.a = rs.a;
` },
    { cond: 'mode == 38', modes: [38], body: `    // hexmosaic: axial hexagonal cell pixelation with subtle edge line (scale=radius px, extra0.x=edge, color1=edgeColor)
    float hr = max(6.0, scale);
    vec2 p = xy / hr;
    vec2 s = vec2(1.0, 1.7320508);
    vec2 h = s * 0.5;
    vec2 a1 = mod(p, s) - h;
    vec2 b1 = mod(p - h, s) - h;
    vec2 gv = dot(a1, a1) < dot(b1, b1) ? a1 : b1;
    vec2 cellCenter = p - gv;
    vec2 huv = clamp((cellCenter * hr) / DESIGN, 0.0, 1.0);
    vec4 hc = sampleClamp(huv);
    float hexDist = max(abs(gv.x), dot(abs(gv), normalize(s)));
    float edgeMask = smoothstep(0.41, 0.495, hexDist) * extra0.x;
    vec3 res = mix(hc.rgb, color1, edgeMask);
    c = mix(c, res, strength);
    a.a = mix(a.a, hc.a, strength);
` },
    { cond: 'mode == 39', modes: [39], body: `    // lightleak: warm organic diagonal film light-leak flare (color1/color2, angle, extra0 = speed, spread)
    float cs = cos(angle), sn = sin(angle);
    vec2 p = uv - 0.5;
    vec2 rp = vec2(p.x * cs - p.y * sn, p.x * sn + p.y * cs);
    float drift = sin(clock * extra0.x * 1.15) * 0.22;
    float spread = max(0.2, extra0.y);
    float edge1 = smoothstep(0.65 * spread, -0.35, rp.x - 0.36 + drift);
    float n1 = 0.65 + 0.35 * fbm(vec2(rp.y * 3.5 + clock * extra0.x * 0.3, rp.x * 2.2));
    float l1 = edge1 * n1 * (0.65 + 0.35 * sin(clock * extra0.x * 0.8 + 1.2));
    float edge2 = smoothstep(0.6 * spread, -0.3, -rp.x - 0.42 - drift * 0.7) * smoothstep(0.75, 0.0, abs(rp.y - 0.15));
    float l2 = edge2 * (0.55 + 0.45 * fbm(vec2(rp.y * 4.2 - clock * extra0.x * 0.25, 3.7)));
    vec3 leak = clamp((color1 * l1 * 0.92 + color2 * l2 * 0.78) * strength, 0.0, 1.0);
    c = 1.0 - (1.0 - c) * (1.0 - leak);
` },
    { cond: 'mode == 40', modes: [40], body: `    // inkwash: sumi-e ink wash painting on xuan paper (color1=ink, color2=paper, extra0.x=edge, scale=grain)
    float rad = max(1.0, scale * 1.4);
    vec2 dx = vec2(rad, 0.0) / DESIGN;
    vec2 dy = vec2(0.0, rad) / DESIGN;
    vec3 lCol = sampleClamp(uv - dx).rgb;
    vec3 rCol = sampleClamp(uv + dx).rgb;
    vec3 tCol = sampleClamp(uv - dy).rgb;
    vec3 bCol = sampleClamp(uv + dy).rgb;
    float edge = length(vec2(luma(lCol - rCol), luma(tCol - bCol)));
    float inkLine = smoothstep(0.035, 0.22, edge * (0.6 + extra0.x));
    float bleed = fbm(xy / max(18.0, scale * 24.0));
    float fiber = fbm(xy * vec2(0.015, 0.09) / max(0.6, scale)) * 0.5 + fbm(xy * 0.04 / max(0.6, scale)) * 0.5;
    float wash = clamp(luma((c + lCol + rCol + tCol + bCol) * 0.2) + (bleed - 0.5) * 0.16, 0.0, 1.0);
    wash = pow(wash, 0.62);
    float stepped = floor(wash * 4.5 + 0.25) / 4.5;
    float mixedLum = mix(wash, stepped, 0.62);
    vec3 paper = color2 * (0.9 + 0.16 * fiber);
    vec3 washed = mix(color1, paper, smoothstep(0.06, 0.88, mixedLum));
    vec3 res = mix(washed, color1 * 0.72, clamp(inkLine * extra0.x * 1.15, 0.0, 1.0));
    c = mix(c, clamp(res, 0.0, 1.0), strength);
` },
    { cond: 'mode == 41', modes: [41], body: `    // caustics: dual-layer underwater caustic light lattice (color1=light, extra0=speed, contrast, scale=cell)
    float cs = max(0.4, scale);
    vec2 p1 = uv * vec2(12.0, 6.8) * cs + vec2(clock * extra0.x * 0.45, clock * extra0.x * 0.22);
    vec2 p2 = vec2(p1.x * 0.78 - p1.y * 0.62, p1.x * 0.62 + p1.y * 0.78) * 1.18 - vec2(clock * extra0.x * 0.35, -clock * extra0.x * 0.28);
    vec2 warp = vec2(sin(p1.y * 1.3 + clock * extra0.x), cos(p2.x * 1.2 - clock * extra0.x * 0.8)) * 0.004 * strength;
    vec4 ws = sampleClamp(uv + warp);
    float w1 = abs(sin(p1.x + sin(p1.y + clock * extra0.x * 0.7)) * cos(p1.y + cos(p1.x - clock * extra0.x * 0.5)));
    float w2 = abs(sin(p2.x + cos(p2.y - clock * extra0.x * 0.6)) * cos(p2.y + sin(p2.x + clock * extra0.x * 0.8)));
    float net = pow(clamp(1.0 - min(w1, w2), 0.0, 1.0), max(0.5, extra0.y) * 3.4);
    float netGlow = pow(clamp(1.0 - w1 * 0.5 - w2 * 0.5, 0.0, 1.0), max(0.5, extra0.y) * 1.6);
    vec3 tint = mix(ws.rgb, ws.rgb * vec3(0.68, 0.90, 1.08), 0.42 * strength);
    vec3 outCol = tint + color1 * (net * 0.56 + netGlow * 0.18) * strength * ws.a;
    c = clamp(outCol, 0.0, 1.0);
    a.a = ws.a;
` },
    { cond: 'mode == 42', modes: [42], body: `    // orton: photographic Orton dream glow (extra0=radius px, boost; color1=glow tint)
    float rad = max(4.0, extra0.x);
    vec3 acc = c * 0.16;
    for(int k = 0; k < 8; k++){
      float ang = float(k) * 0.78539816;
      vec2 dir = vec2(cos(ang), sin(ang)) / DESIGN;
      acc += sampleClamp(uv + dir * rad * 0.5).rgb * 0.06;
      acc += sampleClamp(uv + dir * rad).rgb * 0.045;
    }
    vec3 bloom = clamp(acc * extra0.y, 0.0, 1.0) * color1;
    vec3 softMul = clamp(c * (0.72 + bloom * 0.65), 0.0, 1.0);
    vec3 screened = 1.0 - (1.0 - softMul) * (1.0 - bloom * 0.82);
    c = mix(c, clamp(screened, 0.0, 1.0), strength);
` },
    { cond: 'mode == 43', modes: [43], body: `    // frosted: frosted glass stochastic jitter blur (extra0.x=spread px, scale=grain, color1=glass tint)
    float sp = max(2.0, extra0.x) * strength;
    vec2 gxy = floor(xy / max(0.5, scale));
    vec4 acc = vec4(0.0);
    for(int k = 0; k < 8; k++){
      float kf = float(k) * 13.7;
      vec2 j = vec2(hash12(gxy + vec2(kf, 3.1)), hash12(gxy + vec2(7.3, kf))) * 2.0 - 1.0;
      acc += sampleClamp(uv + (j * sp) / DESIGN);
    }
    acc *= 0.125;
    float sheen = 0.04 + 0.05 * fbm(uv * 5.0);
    vec3 frosted = mix(acc.rgb, color1, 0.14 * strength) + color1 * sheen * strength * acc.a;
    c = clamp(frosted, 0.0, 1.0);
    a.a = mix(a.a, acc.a, strength);
` },
    { cond: 'mode == 44', modes: [44], body: `    // chromawave: psychedelic sinusoidal wave RGB phase split (alpha-aware; freq, extra0=split px, speed)
    float ph = clock * extra0.y * 3.8;
    float wBase = sin(uv.y * freq + ph) * 0.6 + cos(uv.x * freq * 0.72 - ph * 0.8) * 0.4;
    float wR = sin(uv.y * freq + ph + 0.55) * (extra0.x * strength) / DESIGN.x;
    float wG = wBase * (extra0.x * 0.45 * strength) / DESIGN.x;
    float wB = sin(uv.y * freq + ph - 0.55) * (extra0.x * strength) / DESIGN.x;
    vec4 sR = sampleClamp(uv + vec2(wR, wG * 0.35));
    vec4 sG = sampleClamp(uv + vec2(wG, -wR * 0.25));
    vec4 sB = sampleClamp(uv + vec2(wB, wG * 0.35));
    float maxA = max(a.a, max(sR.a, max(sG.a, sB.a)));
    vec3 waveRgb = maxA > 0.001
      ? vec3(sR.r * sR.a, sG.g * sG.a, sB.b * sB.a) / max(0.001, maxA)
      : vec3(0.0);
    c = mix(c, clamp(waveRgb, 0.0, 1.0), strength);
    a.a = mix(a.a, maxA, strength);
` },
    { cond: 'mode == 45', modes: [45], body: `    // sketchbook: colored-pencil storybook sketch on warm paper (extra0.x=edge, scale=stroke, color1=pencil, color2=paper)
    vec2 dx = vec2(max(1.0, scale * 1.1), 0.0) / DESIGN;
    vec2 dy = vec2(0.0, max(1.0, scale * 1.1)) / DESIGN;
    float eX = luma(sampleClamp(uv - dx).rgb - sampleClamp(uv + dx).rgb);
    float eY = luma(sampleClamp(uv - dy).rgb - sampleClamp(uv + dy).rgb);
    float edge = smoothstep(0.04, 0.25, length(vec2(eX, eY)) * (0.7 + extra0.x));
    float lum = luma(c);
    vec3 pastel = mix(vec3(lum), c, 1.18);
    pastel = floor(pastel * 6.0 + 0.5) / 6.0;
    float sp = max(3.5, scale * 5.2);
    float s1Mask = smoothstep(0.28, 0.72, fbm(vec2((xy.x + xy.y) * 0.008, (xy.x - xy.y) * 0.055)));
    float s2Mask = smoothstep(0.32, 0.76, fbm(vec2((xy.x - xy.y) * 0.008 + 5.2, (xy.x + xy.y) * 0.055)));
    float d1 = sin((xy.x + xy.y) / sp * 3.14159 + fbm(xy * 0.025) * 3.2);
    float d2 = sin((xy.x - xy.y) / (sp * 1.15) * 3.14159 + fbm(xy * 0.022 + 7.1) * 3.0);
    float hatch = (smoothstep(0.68, 0.96, d1) * s1Mask * smoothstep(0.62, 0.16, lum)
                 + smoothstep(0.72, 0.97, d2) * s2Mask * smoothstep(0.38, 0.06, lum)) * 0.34;
    float paperGrain = 0.93 + 0.12 * fbm(xy * 0.045);
    vec3 baseCol = mix(color2 * paperGrain, pastel * color2 * 1.12, 0.76);
    baseCol = mix(baseCol, color1, clamp(hatch + edge * extra0.x * 1.1, 0.0, 1.0));
    c = mix(c, clamp(baseCol, 0.0, 1.0), strength);
` },
    { cond: 'mode == 46', modes: [46], body: `    // emboss: directional relief bump shading (angle, scale=bump width, extra0.x=mixColor, color1=stone tint)
    vec2 dir = vec2(cos(angle), sin(angle)) * max(1.0, scale) / DESIGN;
    vec3 sA = sampleClamp(uv - dir).rgb;
    vec3 sB = sampleClamp(uv + dir).rgb;
    float relief = clamp(0.5 + (luma(sB) - luma(sA)) * 3.2, 0.0, 1.0);
    vec3 stone = mix(color1 * (0.35 + relief * 1.1), mix(vec3(relief), c * (0.4 + relief * 1.25), 0.5), clamp(extra0.x, 0.0, 1.0));
    c = mix(c, clamp(stone, 0.0, 1.0), strength);
` },
    { cond: 'mode == 47', modes: [47], body: `    // solarize: Man Ray Sabattier partial tone inversion (extra0.x=threshold, extra0.y=softness, color1=tint)
    float thr = clamp(extra0.x, 0.05, 0.95);
    float soft = max(0.02, extra0.y);
    vec3 inv = 1.0 - c;
    vec3 mask = smoothstep(thr - soft, thr + soft, c);
    vec3 sol = mix(c, inv * mix(vec3(1.0), color1, 0.35), mask);
    c = mix(c, clamp(sol, 0.0, 1.0), strength);
` },
    { cond: 'mode == 48', modes: [48], body: `    // retropal: pixel-block 4-color retro palette mapping (scale=pixel size, extra0.x=palette 0..3)
    float px = max(2.0, scale);
    vec2 stepUv = vec2(px) / DESIGN;
    vec2 q = (floor(uv / stepUv) + 0.5) * stepUv;
    vec4 s = sampleClamp(q);
    float lum = clamp(luma(s.rgb), 0.0, 1.0);
    float pal = extra0.x;
    vec3 p0, p1, p2, p3;
    if(pal > 2.5){ p0 = vec3(0.05, 0.05, 0.06); p1 = vec3(0.32, 0.32, 0.35); p2 = vec3(0.68, 0.68, 0.70); p3 = vec3(0.95, 0.94, 0.91); }
    else if(pal > 1.5){ p0 = vec3(0.04, 0.08, 0.20); p1 = vec3(0.12, 0.34, 0.58); p2 = vec3(0.30, 0.72, 0.90); p3 = vec3(0.86, 0.97, 1.0); }
    else if(pal > 0.5){ p0 = vec3(0.10, 0.05, 0.02); p1 = vec3(0.45, 0.22, 0.04); p2 = vec3(0.85, 0.50, 0.08); p3 = vec3(1.0, 0.86, 0.42); }
    else { p0 = vec3(0.06, 0.22, 0.06); p1 = vec3(0.19, 0.38, 0.19); p2 = vec3(0.55, 0.67, 0.06); p3 = vec3(0.61, 0.74, 0.06); }
    vec3 mapped = lum < 0.25 ? p0 : lum < 0.52 ? p1 : lum < 0.78 ? p2 : p3;
    c = mix(c, mapped, strength);
    a.a = mix(a.a, s.a, strength);
` },
    { cond: 'mode == 49', modes: [49], body: `    // focuspulse: breathing micro-zoom + edge vignette + subtle chromatic fringe (extra0=speed, depth; color1=edge tint)
    float beat = sin(clock * extra0.x * 3.14159) * 0.5 + 0.5;
    float z = 1.0 + extra0.y * 0.08 * beat * strength;
    vec2 zuv = center + (uv - center) / z;
    vec2 off = delta * (0.008 * extra0.y * (0.35 + beat * 0.65) * strength);
    vec4 sR = sampleClamp(zuv + off);
    vec4 sG = sampleClamp(zuv);
    vec4 sB = sampleClamp(zuv - off);
    vec3 col = vec3(sR.r, sG.g, sB.b);
    float vig = smoothstep(0.32, 1.05, r) * (0.28 + 0.42 * beat) * extra0.y * strength;
    c = mix(c, mix(col, color1, vig), strength);
    a.a = mix(a.a, sG.a, strength);
` },
    { cond: 'mode == 50', modes: [50], body: `    // watercolor: wet-edge pigment pooling + soft cotton paper granulation (scale=bleed, extra0.x=edge, color1=paper tint)
    float rPx = max(2.2, scale * 3.8);
    vec2 nOff = (vec2(fbm(xy * 0.018), fbm(xy * 0.018 + 5.7)) - 0.5) * (rPx * 5.2) / DESIGN;
    vec3 w0 = sampleClamp(uv + nOff).rgb;
    vec3 w1 = sampleClamp(uv + nOff + vec2(rPx, 0.0) / DESIGN).rgb;
    vec3 w2 = sampleClamp(uv + nOff - vec2(rPx, 0.0) / DESIGN).rgb;
    vec3 w3 = sampleClamp(uv + nOff + vec2(0.0, rPx) / DESIGN).rgb;
    vec3 w4 = sampleClamp(uv + nOff - vec2(0.0, rPx) / DESIGN).rgb;
    vec3 wash = (w0 * 0.30 + (w1 + w2 + w3 + w4) * 0.175);
    float wl = luma(wash);
    wash = mix(vec3(wl), wash, 1.32);
    float edge = length(w1 - w2) + length(w3 - w4);
    float pool = clamp(edge * extra0.x * 2.1, 0.0, 0.78);
    vec3 paper = mix(vec3(1.0), color1, 0.34) * (0.90 + 0.20 * fbm(xy * 0.07));
    vec3 pigment = mix(wash, wash * wash * 0.72, pool) * paper;
    c = mix(c, clamp(pigment, 0.0, 1.0), strength);
` },
    { cond: 'mode == 51', modes: [51], body: `    // blueprint: Prussian-blue cyanotype technical drawing with coordinate grid + white Sobel edges
    vec2 d = vec2(max(1.0, scale), 0.0) / DESIGN;
    vec2 dy = vec2(0.0, max(1.0, scale)) / DESIGN;
    float eX = luma(sampleClamp(uv - d).rgb - sampleClamp(uv + d).rgb);
    float eY = luma(sampleClamp(uv - dy).rgb - sampleClamp(uv + dy).rgb);
    float edge = smoothstep(0.03, 0.22, length(vec2(eX, eY)) * (0.8 + extra0.x));
    float gs = max(16.0, 48.0 * max(0.5, scale * 0.6));
    float minor = step(0.95, max(fract(xy.x / gs), fract(xy.y / gs))) * 0.14;
    float major = step(0.982, max(fract(xy.x / (gs * 4.0)), fract(xy.y / (gs * 4.0)))) * 0.28;
    float lum = luma(c);
    vec3 bgCol = mix(color1, color1 * 1.45, lum * 0.45);
    vec3 bp = mix(bgCol, color2, clamp(edge + minor + major, 0.0, 1.0));
    c = mix(c, clamp(bp, 0.0, 1.0), strength);
` },
    { cond: 'mode == 52', modes: [52], body: `    // neonedge: glowing neon contour lines over moody dark scene (extra0.x=edgeGain, extra0.y=bgDim, color1/color2)
    vec2 dx = vec2(max(1.0, scale), 0.0) / DESIGN;
    vec2 dy = vec2(0.0, max(1.0, scale)) / DESIGN;
    float gX = luma(sampleClamp(uv + dx).rgb - sampleClamp(uv - dx).rgb);
    float gY = luma(sampleClamp(uv + dy).rgb - sampleClamp(uv - dy).rgb);
    float e = smoothstep(0.035, 0.28, length(vec2(gX, gY)) * extra0.x);
    float eWide = length(sampleClamp(uv + dx * 2.5).rgb - sampleClamp(uv - dx * 2.5).rgb)
                + length(sampleClamp(uv + dy * 2.5).rgb - sampleClamp(uv - dy * 2.5).rgb);
    vec3 nCol = mix(color1, color2, clamp(uv.x * 0.7 + uv.y * 0.3, 0.0, 1.0));
    vec3 dark = c * clamp(extra0.y, 0.0, 1.0);
    c = mix(c, clamp(dark + nCol * (e * 1.35 + eWide * 0.45), 0.0, 1.0), strength);
` },
    { cond: 'mode == 53', modes: [53], body: `    // anamorphic: horizontal sci-fi blue/gold lens flare streaks off bright highlights (extra0=threshold, intensity)
    vec3 streak = vec3(0.0);
    float thr = clamp(extra0.x, 0.15, 0.96);
    for(int k = -12; k <= 12; k++){
      float w = 1.0 - abs(float(k)) / 13.0;
      vec2 suv = clamp(uv + vec2(float(k) * 0.03 * max(0.5, scale), 0.0), 0.0, 1.0);
      vec3 sp = texture(photo, suv).rgb;
      float hi = max(0.0, luma(sp) - thr) / max(0.04, 1.0 - thr);
      streak += sp * hi * w * w;
    }
    vec3 flare = (streak * 0.42) * mix(color1, vec3(1.0), 0.28) * max(0.2, extra0.y);
    c = mix(c, clamp(1.0 - (1.0 - c) * (1.0 - clamp(flare, 0.0, 1.0)), 0.0, 1.0), strength);
` },
    { cond: 'mode == 54', modes: [54], body: `    // frostedge: crystalline ice frost creeping from frame borders (extra0.x=reach, scale=crystal, color1=ice)
    vec2 p = (uv - 0.5) * 2.0;
    float edgeDist = max(abs(p.x), abs(p.y));
    float ice = fbm(xy * 0.025 / max(0.5, scale)) * 0.55 + fbm(xy * 0.09 / max(0.5, scale)) * 0.45;
    float mask = smoothstep(1.15 - extra0.x * 0.72, 1.02, edgeDist + ice * 0.42);
    vec2 refr = (vec2(vnoise(xy * 0.08), vnoise(xy * 0.08 + 11.3)) - 0.5) * 0.025 * mask * strength;
    vec4 fs = sampleClamp(uv + refr);
    float sparkle = step(0.92, vnoise(floor(xy / max(1.0, scale * 2.0)) * 0.7)) * mask;
    vec3 icy = mix(fs.rgb, color1 * (0.78 + 0.35 * ice), mask * 0.68) + vec3(sparkle * 0.45);
    c = mix(c, clamp(icy, 0.0, 1.0), strength);
    a.a = mix(a.a, fs.a, strength);
` },
    { cond: 'mode == 55', modes: [55], body: `    // infrared: Kodak Aerochrome false-color infrared (foliage/greens -> crimson, blue skies -> deep obsidian)
    vec3 ir = vec3(
      clamp(c.g * 1.48 + c.r * 0.25 - c.b * 0.12, 0.0, 1.0),
      clamp(c.r * 0.72 + c.g * 0.18 + (1.0 - c.b) * 0.08, 0.0, 1.0),
      clamp(c.b * 0.48 + c.r * 0.22 - c.g * 0.08, 0.0, 1.0)
    );
    float skyMask = smoothstep(0.08, 0.42, c.b - max(c.r, c.g));
    ir = mix(ir, vec3(0.03, 0.04, 0.08) + color1 * 0.12, skyMask * 0.75);
    ir = clamp((ir - 0.5) * max(0.5, extra0.x) + 0.5, 0.0, 1.0);
    c = mix(c, ir, strength);
` },
    { cond: 'mode == 56', modes: [56], body: `    // ledmatrix: glowing circular RGB diode screen billboard (scale=pitch px, extra0.x=glow)
    float pitch = max(4.0, scale);
    vec2 cell = (floor(xy / pitch) + 0.5) * pitch;
    vec2 cellUv = clamp(cell / DESIGN, 0.0, 1.0);
    vec3 sc = sampleClamp(cellUv).rgb;
    vec2 f = fract(xy / pitch) - 0.5;
    float d = length(f);
    float dotMask = smoothstep(0.49, 0.24, d);
    float glowRing = smoothstep(0.65, 0.2, d) * 0.22 * extra0.x;
    vec3 diode = pow(max(sc, vec3(0.0)), vec3(0.8)) * (dotMask * (1.35 + extra0.x * 0.65) + glowRing);
    vec3 led = mix(vec3(0.025, 0.03, 0.04) + sc * glowRing * 0.5, clamp(diode, 0.0, 1.0), dotMask);
    c = mix(c, led, strength);
` },
    { cond: 'mode == 57', modes: [57], body: `    // filmweave: vintage projector gate weave jitter + rounded aperture matte + warm corner flicker
    float fi = floor(clock * 18.0);
    vec2 jit = (vec2(hash12(vec2(fi, 1.7)), hash12(vec2(fi, 9.3))) - 0.5) * vec2(0.008, 0.012) * max(0.2, extra0.x) * strength;
    vec4 ws = sampleClamp(uv + jit);
    vec2 p = abs(uv - 0.5) * 2.0;
    float box = length(max(p - vec2(0.88, 0.84), 0.0));
    float gate = 1.0 - smoothstep(0.06, 0.14, box);
    float flick = 0.93 + 0.07 * sin(fi * 17.3) + 0.04 * (hash12(vec2(fi, 4.1)) - 0.5);
    vec3 aged = ws.rgb * flick * mix(vec3(1.0), vec3(1.06, 0.97, 0.86), 0.45) * gate;
    c = mix(c, clamp(aged, 0.0, 1.0), strength);
    a.a = mix(a.a, ws.a, strength);
` },
    { cond: 'mode == 58', modes: [58], body: `    // prismtunnel: radial kaleidoscopic zoom vortex with spectral dispersion (extra0=rings, speed)
    vec2 dv = (uv - center) * vec2(1.777778, 1.0);
    float dist = max(0.002, length(dv));
    float ang = atan(dv.y, dv.x) + clock * extra0.y * 0.4 + sin(log(dist) * extra0.x - clock * extra0.y) * 0.25;
    float rad = pow(dist, 0.85) * (0.9 + 0.18 * sin(log(dist) * extra0.x * 2.0 - clock * extra0.y * 2.0));
    vec2 baseDir = vec2(cos(ang), sin(ang)) * vec2(1.0 / 1.777778, 1.0);
    vec2 uvR = center + baseDir * (rad * 1.025);
    vec2 uvG = center + baseDir * rad;
    vec2 uvB = center + baseDir * (rad * 0.975);
    vec3 tCol = vec3(sampleClamp(uvR).r, sampleClamp(uvG).g, sampleClamp(uvB).b);
    c = mix(c, clamp(tCol, 0.0, 1.0), strength);
` },
    { cond: 'mode == 59', modes: [59], body: `    // comicink: crisp manga screentone dots + bold inked outlines + high-key contrast
    vec2 dx = vec2(max(1.0, scale * 0.9), 0.0) / DESIGN;
    vec2 dy = vec2(0.0, max(1.0, scale * 0.9)) / DESIGN;
    float edge = smoothstep(0.04, 0.24, length(vec2(
      luma(sampleClamp(uv - dx).rgb - sampleClamp(uv + dx).rgb),
      luma(sampleClamp(uv - dy).rgb - sampleClamp(uv + dy).rgb)
    )) * (0.8 + extra0.x));
    float lum = pow(clamp(luma(c), 0.0, 1.0), 0.58);
    vec2 q = mat2(0.7071, -0.7071, 0.7071, 0.7071) * xy / max(4.0, scale * 5.2);
    float dot = step(length(fract(q) - 0.5), 0.32);
    float dot2 = step(length(fract(q) - 0.5), 0.20);
    float tone = lum > 0.72 ? 0.97 : lum > 0.48 ? mix(0.95, 0.32, dot2) : lum > 0.26 ? mix(0.86, 0.16, dot) : lum > 0.12 ? mix(0.42, 0.08, dot) : 0.06;
    vec3 manga = mix(color2 * tone, color1, edge);
    c = mix(c, clamp(manga, 0.0, 1.0), strength);` },
  ];
  const MODE_SNIPPETS = {};
  for (const g of MODE_GROUPS) for (const k of g.modes) MODE_SNIPPETS[k] = g.body;
  const FRAGMENT = FRAG_HEADER + MODE_GROUPS.map((g, i) => (i === 0 ? '  ' : '  }else ') + `if(${g.cond}){\n${g.body}`).join('') + FRAG_FOOTER;

  function hexToVec3(hex, fb = [0, 0, 0]) {
    const m = /^#?([0-9a-f]{6})$/i.exec(String(hex || ''));
    if (!m) return fb;
    const v = parseInt(m[1], 16);
    return [((v >> 16) & 255) / 255, ((v >> 8) & 255) / 255, (v & 255) / 255];
  }

  function hexRgb(hex) {
    const m = /^#?([0-9a-f]{6})$/i.exec(String(hex || ''));
    if (!m) return [0, 0, 0];
    const v = parseInt(m[1], 16);
    return [(v >> 16) & 255, (v >> 8) & 255, v & 255];
  }

  function packUniforms(kind, p) {
    const c1 = hexToVec3(p.color, kind === 'halation' ? [1, 0.29, 0.12] : [1, 1, 1]);
    const c2 = hexToVec3(p.color2, [1, 0.85, 0.65]);
    const e0 = [0, 0, 0, 0];
    const e1 = [0, 0, 0, 0];
    let amount = p.amount != null ? +p.amount : 1;
    let scale = +p.scale || 1;
    let angle = (+p.angle || 0) * Math.PI / 180;
    let levels = Math.round(+p.levels || 3);
    if (kind === 'levels') { e0[0] = +p.black || 0; e0[1] = p.white != null ? +p.white : 1; e0[2] = p.gamma != null ? +p.gamma : 1; }
    else if (kind === 'vignette') { e0[0] = p.radius != null ? +p.radius : 0.52; e0[1] = p.feather != null ? +p.feather : 0.55; e0[2] = p.roundness != null ? +p.roundness : 1; }
    else if (kind === 'mosaic') { e0[0] = p.block != null ? +p.block : 22; }
    else if (kind === 'chroma') { e0[0] = p.distance != null ? +p.distance : 16; e1[0] = p.mode === '径向' ? 1 : 0; }
    else if (kind === 'glitch') { e0[0] = p.split != null ? +p.split : 20; scale = p.scale != null ? +p.scale : 32; }
    else if (kind === 'halation') { e0[0] = p.threshold != null ? +p.threshold : 0.62; e0[1] = p.radius != null ? +p.radius : 28; }
    else if (kind === 'kuwahara') { e0[0] = p.radius != null ? +p.radius : 3; scale = p.scale != null ? +p.scale : 1.5; }
    else if (kind === 'swirl') { e0[0] = p.radius != null ? +p.radius : 0.55; }
    else if (kind === 'kaleido') { e0[0] = p.segments != null ? +p.segments : 6; }
    else if (kind === 'prism') { e0[0] = p.distance != null ? +p.distance : 18; }
    else if (kind === 'posterize') { e0[0] = p.edge != null ? +p.edge : 0.35; levels = Math.round(p.levels != null ? +p.levels : 5); scale = p.scale != null ? +p.scale : 1.5; }
    else if (kind === 'splittoning') { e0[0] = p.balance != null ? +p.balance : 0; e0[1] = p.contrast != null ? +p.contrast : 0.1; }
    else if (kind === 'tiltshift') { e0[0] = p.focus != null ? +p.focus : 0.24; e0[1] = p.radius != null ? +p.radius : 18; e0[2] = p.sat != null ? +p.sat : 0.35; }
    else if (kind === 'nightvision') {
      e0[0] = p.grain != null ? +p.grain : 0.65;
      e0[1] = p.vignette != null ? +p.vignette : 0.85;
      e0[2] = p.mode === '冷蓝微光' ? 2 : (p.mode === '琥珀磷光' ? 1 : 0);
    } else if (kind === 'thermal') {
      e0[0] = p.contrast != null ? +p.contrast : 1.25;
      e0[1] = p.palette === '黑白热感' ? 2 : (p.palette === '极光光谱' ? 1 : 0);
    } else if (kind === 'bloomgpu') {
      e0[0] = p.threshold != null ? +p.threshold : 0.55;
      e0[1] = p.radius != null ? +p.radius : 32;
    } else if (kind === 'radialblur') {
      e0[0] = p.spread != null ? +p.spread : 0.65;
    } else if (kind === 'vhs') {
      e0[0] = p.wobble != null ? +p.wobble : 4.5;
      e0[1] = p.noise != null ? +p.noise : 0.8;
    } else if (kind === 'godrays') {
      e0[0] = p.decay != null ? +p.decay : 0.92;
      e0[1] = p.density != null ? +p.density : 0.85;
      e0[2] = p.threshold != null ? +p.threshold : 0.45;
    } else if (kind === 'rainglass') {
      e0[0] = p.density != null ? +p.density : 1.0;
      e0[1] = p.blur != null ? +p.blur : 0.55;
    } else if (kind === 'crosshatch') {
      e0[0] = p.edge != null ? +p.edge : 0.85;
      scale = p.scale != null ? +p.scale : 1.8;
    } else if (kind === 'oldfilm') {
      e0[0] = p.scratches != null ? +p.scratches : 0.75;
      e0[1] = p.flicker != null ? +p.flicker : 0.65;
    } else if (kind === 'duotone') {
      e0[0] = p.contrast != null ? +p.contrast : 1.25;
    } else if (kind === 'anaglyph') {
      e0[0] = p.distance != null ? +p.distance : 18;
    } else if (kind === 'waterripple') {
      e0[0] = p.decay != null ? +p.decay : 1.6;
      e0[1] = p.speed != null ? +p.speed : 1.0;
    } else if (kind === 'hexmosaic') {
      scale = p.scale != null ? +p.scale : 22;
      e0[0] = p.edge != null ? +p.edge : 0.25;
    } else if (kind === 'lightleak') {
      e0[0] = p.speed != null ? +p.speed : 0.8;
      e0[1] = p.spread != null ? +p.spread : 0.78;
    } else if (kind === 'inkwash') {
      e0[0] = p.edge != null ? +p.edge : 0.9;
      scale = p.scale != null ? +p.scale : 1.6;
    } else if (kind === 'caustics') {
      e0[0] = p.speed != null ? +p.speed : 0.9;
      e0[1] = p.contrast != null ? +p.contrast : 1.6;
      scale = p.scale != null ? +p.scale : 1.2;
    } else if (kind === 'orton') {
      e0[0] = p.radius != null ? +p.radius : 24;
      e0[1] = p.boost != null ? +p.boost : 1.25;
    } else if (kind === 'frosted') {
      e0[0] = p.spread != null ? +p.spread : 18;
      scale = p.scale != null ? +p.scale : 1.5;
    } else if (kind === 'chromawave') {
      e0[0] = p.split != null ? +p.split : 16;
      e0[1] = p.speed != null ? +p.speed : 1.1;
    } else if (kind === 'sketchbook') {
      e0[0] = p.edge != null ? +p.edge : 0.78;
      scale = p.scale != null ? +p.scale : 1.8;
    } else if (kind === 'emboss') {
      e0[0] = p.colorMix != null ? +p.colorMix : 0.25;
      scale = p.scale != null ? +p.scale : 2.4;
    } else if (kind === 'solarize') {
      e0[0] = p.threshold != null ? +p.threshold : 0.5;
      e0[1] = p.soft != null ? +p.soft : 0.14;
    } else if (kind === 'retropal') {
      scale = p.scale != null ? +p.scale : 6;
      e0[0] = p.palette === '黑白胶版' ? 3 : p.palette === '冰蓝电波' ? 2 : p.palette === '琥珀终端' ? 1 : 0;
    } else if (kind === 'focuspulse') {
      e0[0] = p.speed != null ? +p.speed : 1.2;
      e0[1] = p.depth != null ? +p.depth : 0.85;
    } else if (kind === 'watercolor') {
      scale = p.scale != null ? +p.scale : 1.6;
      e0[0] = p.edge != null ? +p.edge : 0.85;
    } else if (kind === 'blueprint') {
      scale = p.scale != null ? +p.scale : 1.5;
      e0[0] = p.edge != null ? +p.edge : 0.9;
    } else if (kind === 'neonedge') {
      scale = p.scale != null ? +p.scale : 1.8;
      e0[0] = p.edge != null ? +p.edge : 1.8;
      e0[1] = p.bgDim != null ? +p.bgDim : 0.22;
    } else if (kind === 'anamorphic') {
      scale = p.scale != null ? +p.scale : 1.2;
      e0[0] = p.threshold != null ? +p.threshold : 0.58;
      e0[1] = p.intensity != null ? +p.intensity : 1.2;
    } else if (kind === 'frostedge') {
      scale = p.scale != null ? +p.scale : 1.4;
      e0[0] = p.reach != null ? +p.reach : 0.72;
    } else if (kind === 'infrared') {
      e0[0] = p.contrast != null ? +p.contrast : 1.2;
    } else if (kind === 'ledmatrix') {
      scale = p.scale != null ? +p.scale : 10;
      e0[0] = p.glow != null ? +p.glow : 0.8;
    } else if (kind === 'filmweave') {
      e0[0] = p.jitter != null ? +p.jitter : 1.0;
    } else if (kind === 'prismtunnel') {
      e0[0] = p.rings != null ? +p.rings : 4.5;
      e0[1] = p.speed != null ? +p.speed : 0.85;
    } else if (kind === 'comicink') {
      scale = p.scale != null ? +p.scale : 1.6;
      e0[0] = p.edge != null ? +p.edge : 0.95;
    }
    return { amount, scale, angle, levels, c1, c2, e0, e1 };
  }

  const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

  function thermalFallback(t, pal) {
    t = Math.max(0, Math.min(1, t));
    if (pal > 1.5) return [t * 255, t * 255, t * 255];
    const stops = pal > 0.5
      ? [[8, 5, 41], [0, 115, 209], [13, 224, 140], [242, 235, 56], [255, 71, 46]]
      : [[5, 3, 20], [71, 8, 122], [214, 36, 46], [250, 158, 20], [255, 250, 219]];
    const scaled = t * 4, idx0 = Math.min(3, Math.floor(scaled)), f = scaled - idx0;
    const a = stops[idx0], b = stops[idx0 + 1];
    return [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f];
  }

  function software(g, i, kind, p, clock, map) {
    const w = g.canvas.width, h = g.canvas.height, buf = g.getImageData(0, 0, w, h), dst = buf.data;
    const a = p.amount != null ? +p.amount : 1;
    if (map) { MW.FilmColor.pixels(dst, map, a); g.putImageData(buf, 0, 0); return; }
    const orig = dst.slice(), sx = 1920 / w, sy = 1080 / h;
    const u = packUniforms(kind, p);
    const scale = u.scale || 1, lv = Math.max(1, u.levels - 1);
    const cA = Math.cos(u.angle), sA = Math.sin(u.angle);
    const idx = (x, y) => 4 * (Math.max(0, Math.min(w - 1, Math.round(x))) + w * Math.max(0, Math.min(h - 1, Math.round(y))));
    const c1b = hexRgb(p.color), c2b = hexRgb(p.color2);
    let seed = (Math.floor(clock * 30) + 1) * 487;
    const rand = () => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return seed / 4294967296; };

    for (let y = 0, base = 0; y < h; y++) for (let x = 0; x < w; x++, base += 4) {
      const X = x * sx, Y = y * sy, du = x / w - p.cx, dv = y / h - p.cy, rr = 3.16049 * du * du + dv * dv;
      if (i === 2 || i === 5 || i === 4 || i === 6) {
        let src;
        if (i === 4) src = idx(x + a * 17 / sx * Math.sin(Y / scale + 3 * clock + Math.sin(X / scale)), y + a * 7 / sy * Math.cos(X / scale * 1.35 - clock * 2 + Math.sin(Y / scale + clock)));
        else { const r = Math.sqrt(rr), d = i === 2 ? -.43 * a * rr / (1 + rr) : i === 5 ? .025 * a * Math.sin(r * (p.freq || 1) - clock * 6.283) / ((1 + r) * Math.max(.001, r)) : .22 * a * rr; src = idx(x + w * du * d, y + h * dv * d); }
        const amt = i === 6 ? 1 - a * (.11 - .11 * Math.sin(Y * 1.65 + clock * 3) + .32 * rr) : 1;
        for (let j = 0; j < 3; j++) dst[base + j] = orig[src + j] * amt;
        dst[base + 3] = orig[src + 3];
      } else if (i === 3 || i === 7) {
        const r = Math.max(1, Math.round(scale / sx)), L = idx(x - r, y), R = idx(x + r, y), T = idx(x, y - r), B = idx(x, y + r);
        const edge = 255 - Math.min(255, Math.hypot(orig[L + 1] - orig[R + 1], orig[T + 1] - orig[B + 1]) * 4);
        for (let j = 0; j < 3; j++) { const avg = (orig[L + j] + orig[R + j] + orig[T + j] + orig[B + j]) / 4, q = base + j; dst[q] += i === 3 ? (a > 0 ? 3 : 1) * a * (orig[q] - avg) : a * (edge - orig[q]); }
      } else if (i === 8) {
        const dx = (X * cA - Y * sA) / scale, dy = (X * sA + Y * cA) / scale, lum = (orig[base] * .21 + orig[base + 1] * .72 + orig[base + 2] * .07) / 255;
        const print = Math.hypot(dx - Math.floor(dx) - .5, dy - Math.floor(dy) - .5) < .67 * Math.sqrt(Math.max(0, 1 - lum)) ? 16 : 245;
        for (let j = 0; j < 3; j++) dst[base + j] += a * (print - orig[base + j]);
      } else if (i === 9) {
        const d = BAYER[(Math.floor(X / scale) % 4) + 4 * (Math.floor(Y / scale) % 4)] / 16;
        for (let j = base; j < base + 3; j++) dst[j] += a * (Math.floor(orig[j] * lv / 255 + d) * 255 / lv - orig[j]);
      } else if (i === 10) {
        const delta = a * (rand() - .5) * 127.5;
        for (let j = 0; j < 3; j++) dst[base + j] += delta;
      } else if (i === 11) {
        const lo = Math.min(u.e0[0], u.e0[1] - .01) * 255, span = Math.max(1, u.e0[1] * 255 - lo), invG = 1 / Math.max(.2, u.e0[2]);
        for (let j = 0; j < 3; j++) { const mv = Math.pow(Math.max(0, Math.min(1, (orig[base + j] - lo) / span)), invG) * 255; dst[base + j] = orig[base + j] + (mv - orig[base + j]) * a; }
      } else if (i === 12) {
        const lum = (orig[base] * .2126 + orig[base + 1] * .7152 + orig[base + 2] * .0722) / 255;
        for (let j = 0; j < 3; j++) { const mv = c1b[j] + (c2b[j] - c1b[j]) * lum; dst[base + j] = orig[base + j] + (mv - orig[base + j]) * a; }
      } else if (i === 13) {
        const dy = dv * (1 / 1.777778) * Math.max(.3, u.e0[2]), dist = Math.hypot(du, dy) * 2;
        const r0 = Math.max(.05, u.e0[0]), r1 = r0 + Math.max(.05, u.e0[1]);
        const vig = Math.max(0, Math.min(1, (dist - r0) / (r1 - r0)));
        const k = vig * vig * (3 - 2 * vig) * a;
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (c1b[j] - orig[base + j]) * k;
      } else if (i === 14) {
        const blk = Math.max(2, u.e0[0] / sx);
        const q = idx((Math.floor(x / blk) + .5) * blk, (Math.floor(y / blk) + .5) * blk);
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (orig[q + j] - orig[base + j]) * a;
      } else if (i === 15) {
        const dist = u.e0[0] * a / sx, ox = u.e1[0] > .5 ? du * dist * .25 : cA * dist, oy = u.e1[0] > .5 ? dv * dist * .25 : sA * dist;
        dst[base] = orig[idx(x - ox, y - oy)]; dst[base + 2] = orig[idx(x + ox, y + oy) + 2];
      } else if (i === 20) {
        const rad = Math.max(.05, u.e0[0]), dx = du * 1.777778, d = Math.hypot(dx, dv);
        if (d < rad) {
          const pct = (rad - d) / rad, th = pct * pct * u.angle * a, sn = Math.sin(th), cs = Math.cos(th);
          const src = idx((p.cx + (dx * cs - dv * sn) / 1.777778) * w, (p.cy + dx * sn + dv * cs) * h);
          for (let j = 0; j < 4; j++) dst[base + j] = orig[src + j];
        }
      } else if (i === 21) {
        const segs = Math.max(3, Math.round(u.e0[0])), dx = du * 1.777778, d = Math.hypot(dx, dv), sec = (Math.PI * 2) / segs;
        let ang = ((Math.atan2(dv, dx) + u.angle + clock * .35) % sec + sec) % sec;
        if (ang > sec * .5) ang = sec - ang;
        const src = idx((p.cx + Math.cos(ang) * d / 1.777778) * w, (p.cy + Math.sin(ang) * d) * h);
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (orig[src + j] - orig[base + j]) * a;
      } else if (i === 23) {
        const lvs = Math.max(2, Math.round(u.levels));
        for (let j = 0; j < 3; j++) { const q = Math.floor((orig[base + j] / 255) * lvs) / (lvs - 1) * 255; dst[base + j] = orig[base + j] + (q - orig[base + j]) * a; }
      } else if (i === 24) {
        const lum = Math.max(0, Math.min(1, (orig[base] * .2126 + orig[base + 1] * .7152 + orig[base + 2] * .0722) / 255 + u.e0[0] * .35));
        const sh = Math.max(0, 1 - lum / .62), hi = Math.max(0, (lum - .38) / .62);
        for (let j = 0; j < 3; j++) {
          let v = orig[base + j] / 255;
          v = v * (1 - sh * .45) + (c1b[j] / 255) * (.45 + lum) * (sh * .45);
          v = v * (1 - hi * .45) + (c2b[j] / 255) * (.35 + lum) * (hi * .45);
          v = (v - .5) * (1 + u.e0[1]) + .5;
          dst[base + j] = orig[base + j] + (Math.max(0, Math.min(1, v)) * 255 - orig[base + j]) * a;
        }
      } else if (i === 26) {
        const lum = Math.pow(Math.max(1e-4, (orig[base] * .2126 + orig[base + 1] * .7152 + orig[base + 2] * .0722) / 255), .72) * 1.28;
        const ph = u.e0[2] > 1.5 ? [115, 219, 255] : (u.e0[2] > .5 ? [255, 199, 71] : [89, 255, 107]);
        const nv = Math.max(0, Math.min(1, lum + (rand() - .5) * .22 * u.e0[0]));
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (ph[j] * nv - orig[base + j]) * a;
      } else if (i === 27) {
        const lum = ((orig[base] * .2126 + orig[base + 1] * .7152 + orig[base + 2] * .0722) / 255 - .5) * u.e0[0] + .5;
        const col = thermalFallback(lum, u.e0[1]);
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (col[j] - orig[base + j]) * a;
      } else if (i === 17) {
        const shift = (Math.sin(Math.floor(Y / Math.max(6, scale)) * 12.7 + Math.floor(clock * 14) * 7.3) > 0.65) ? Math.sin(Y + clock * 40) * 40 * a / sx : 0;
        const sr = idx(x + shift + u.e0[0] * a / sx, y), sb = idx(x + shift - u.e0[0] * a / sx, y), sg = idx(x + shift, y);
        dst[base] = orig[base] + (orig[sr] - orig[base]) * a;
        dst[base + 1] = orig[base + 1] + (orig[sg + 1] - orig[base + 1]) * a;
        dst[base + 2] = orig[base + 2] + (orig[sb + 2] - orig[base + 2]) * a;
      } else if (i === 16) {
        const wave = Math.sin(Y / Math.max(12, scale) * 3.2 + clock * 2.4) * 28 * a / sx;
        const src = idx(x + wave, y);
        for (let j = 0; j < 4; j++) dst[base + j] = orig[src + j];
      } else if (i === 18 || i === 28) {
        const lum = (orig[base] * .2126 + orig[base + 1] * .7152 + orig[base + 2] * .0722) / 255;
        const k = Math.max(0, (lum - u.e0[0]) / Math.max(.05, 1 - u.e0[0])) * a * .55;
        for (let j = 0; j < 3; j++) dst[base + j] = Math.min(255, orig[base + j] + c1b[j] * k);
      } else if (i === 22) {
        const off = u.e0[0] * a / sx;
        dst[base] = orig[idx(x - off, y)]; dst[base + 2] = orig[idx(x + off, y) + 2];
      } else if (i === 25) {
        const dist = Math.abs(-du * sA + dv * cA);
        if (dist > u.e0[0] * .5) {
          const r = Math.max(1, Math.round(u.e0[1] * .35 / sx)), L = idx(x - r, y), R = idx(x + r, y);
          for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + ((orig[L + j] + orig[R + j]) * .5 - orig[base + j]) * a;
        }
      } else if (i === 19) {
        const L = idx(x - 2, y), R = idx(x + 2, y), T = idx(x, y - 2), B = idx(x, y + 2);
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + ((orig[L + j] + orig[R + j] + orig[T + j] + orig[B + j]) * .25 - orig[base + j]) * a;
      } else if (i === 29) {
        const ox = du * u.e0[0] * 0.08 * a * w, oy = dv * u.e0[0] * 0.08 * a * h;
        const s1 = idx(x - ox, y - oy), s2 = idx(x - ox * 2, y - oy * 2);
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + ((orig[s1 + j] + orig[s2 + j]) * .5 - orig[base + j]) * a;
      } else if (i === 30) {
        const wv = Math.sin(Y * 0.04 + clock * 4) * u.e0[0] * a / sx;
        const sr = idx(x + wv + 6 * a / sx, y), sb = idx(x + wv - 6 * a / sx, y), sg = idx(x + wv, y);
        const sn = (rand() - .5) * 40 * u.e0[1] * a;
        dst[base] = orig[base] + (orig[sr] + sn - orig[base]) * a;
        dst[base + 1] = orig[base + 1] + (orig[sg + 1] + sn - orig[base + 1]) * a;
        dst[base + 2] = orig[base + 2] + (orig[sb + 2] + sn - orig[base + 2]) * a;
      } else if (i === 31) {
        const rx = x + (p.cx * w - x) * 0.14 * u.e0[1], ry = y + (p.cy * h - y) * 0.14 * u.e0[1];
        const s = idx(rx, ry), lum = (orig[s] * .21 + orig[s + 1] * .72 + orig[s + 2] * .07) / 255;
        const k = Math.max(0, (lum - u.e0[2]) / Math.max(.05, 1 - u.e0[2])) * a * .65;
        for (let j = 0; j < 3; j++) dst[base + j] = Math.min(255, orig[base + j] + c1b[j] * k);
      } else if (i === 32) {
        const off = Math.sin(X * 0.18 + clock * 5 + Math.floor(Y / 16)) * 5 * a / sx;
        const s = idx(x + off, y + Math.cos(X * 0.09 + clock * 3) * 3 * a / sy);
        for (let j = 0; j < 4; j++) dst[base + j] = orig[base + j] + (orig[s + j] - orig[base + j]) * a;
      } else if (i === 33) {
        const lum = (orig[base] * .2126 + orig[base + 1] * .7152 + orig[base + 2] * .0722) / 255;
        const sp = Math.max(3, scale * 3.8);
        const h1 = Math.abs((((X + Y) / sp) % 1 + 1) % 1 - .5) < .14 && lum < .78;
        const h2 = Math.abs((((X - Y) / sp) % 1 + 1) % 1 - .5) < .16 && lum < .50;
        const ink = h1 || h2 ? 1 : 0;
        for (let j = 0; j < 3; j++) {
          const mv = ink ? c1b[j] : c2b[j] * .65 + orig[base + j] * .35;
          dst[base + j] = orig[base + j] + (mv - orig[base + j]) * a;
        }
      } else if (i === 34) {
        const lum = (orig[base] * .2126 + orig[base + 1] * .7152 + orig[base + 2] * .0722);
        const fl = 1 + (Math.sin(Math.floor(clock * 16) * 19.3) * .12 * u.e0[1]) * a;
        const sep = [lum * 1.08 * fl, lum * .94 * fl, lum * .74 * fl];
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (Math.min(255, sep[j]) - orig[base + j]) * a;
      } else if (i === 35) {
        const lum = Math.max(0, Math.min(1, ((orig[base] * .2126 + orig[base + 1] * .7152 + orig[base + 2] * .0722) / 255 - .5) * u.e0[0] + .5));
        for (let j = 0; j < 3; j++) {
          const dt = c1b[j] + (c2b[j] - c1b[j]) * lum;
          dst[base + j] = orig[base + j] + (dt - orig[base + j]) * a;
        }
      } else if (i === 36) {
        const ox = cA * u.e0[0] * a / sx, oy = sA * u.e0[0] * a / sy;
        const sL = idx(x - ox, y - oy), sR = idx(x + ox, y + oy);
        const lumL = orig[sL] * .299 + orig[sL + 1] * .587 + orig[sL + 2] * .114;
        dst[base] = orig[base] + (lumL - orig[base]) * a;
        dst[base + 1] = orig[base + 1] + (orig[sR + 1] * .82 + orig[sR + 2] * .18 - orig[base + 1]) * a;
        dst[base + 2] = orig[base + 2] + (orig[sR + 1] * .18 + orig[sR + 2] * .82 - orig[base + 2]) * a;
      } else if (i === 37) {
        const r = Math.sqrt(rr), wv = Math.sin(r * (p.freq || 28) - clock * u.e0[1] * 5) * Math.exp(-r * Math.max(.1, u.e0[0]));
        const inv = r > .001 ? wv * .022 * a / r : 0;
        const s = idx(x + du * inv * w, y + dv * inv * h);
        for (let j = 0; j < 4; j++) dst[base + j] = orig[s + j];
      } else if (i === 38) {
        const hr = Math.max(4, scale / sx), syH = hr * 1.7320508;
        const gx = Math.round(x / hr) * hr, gy = Math.round(y / syH) * syH;
        const s = idx(gx, gy);
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (orig[s + j] - orig[base + j]) * a;
      } else if (i === 39) {
        const rx = (x / w - .5) * cA - (y / h - .5) * sA;
        const k1 = Math.max(0, Math.min(1, (rx + .35) / Math.max(.2, u.e0[1]))) * a * .65;
        const k2 = Math.max(0, Math.min(1, (-rx + .15) / Math.max(.2, u.e0[1]))) * a * .42;
        for (let j = 0; j < 3; j++) {
          const leak = Math.min(255, c1b[j] * k1 + c2b[j] * k2);
          dst[base + j] = 255 - ((255 - orig[base + j]) * (255 - leak)) / 255;
        }
      } else if (i === 40) {
        const lum = (orig[base] * .2126 + orig[base + 1] * .7152 + orig[base + 2] * .0722) / 255;
        const st = Math.floor(lum * 4.5 + .25) / 4.5;
        const L = idx(x - 1, y), R = idx(x + 1, y), T = idx(x, y - 1), B = idx(x, y + 1);
        const edge = Math.min(1, Math.hypot(orig[L + 1] - orig[R + 1], orig[T + 1] - orig[B + 1]) / 120 * u.e0[0]);
        for (let j = 0; j < 3; j++) {
          const wash = c1b[j] + (c2b[j] - c1b[j]) * st;
          const mv = wash * (1 - edge * .85) + c1b[j] * edge * .85;
          dst[base + j] = orig[base + j] + (mv - orig[base + j]) * a;
        }
      } else if (i === 41) {
        const px = (x / w) * 12 * scale + clock * u.e0[0] * .45;
        const py = (y / h) * 6.8 * scale + clock * u.e0[0] * .22;
        const w1 = Math.abs(Math.sin(px + Math.sin(py)) * Math.cos(py + Math.cos(px)));
        const net = Math.pow(Math.max(0, 1 - w1), Math.max(.5, u.e0[1]) * 1.8) * a;
        for (let j = 0; j < 3; j++) dst[base + j] = Math.min(255, orig[base + j] + c1b[j] * net * .8);
      } else if (i === 42) {
        const r = Math.max(1, Math.round(u.e0[0] * .35 / sx));
        const L = idx(x - r, y), R = idx(x + r, y), T = idx(x, y - r), B = idx(x, y + r);
        for (let j = 0; j < 3; j++) {
          const bl = Math.min(255, ((orig[base + j] + orig[L + j] + orig[R + j] + orig[T + j] + orig[B + j]) / 5) * u.e0[1]) * (c1b[j] / 255);
          const sc = 255 - ((255 - orig[base + j]) * (255 - bl * .8)) / 255;
          dst[base + j] = orig[base + j] + (sc - orig[base + j]) * a;
        }
      } else if (i === 43) {
        const sp = Math.max(1, u.e0[0] * a / sx);
        const s1 = idx(x + (rand() * 2 - 1) * sp, y + (rand() * 2 - 1) * sp);
        for (let j = 0; j < 3; j++) dst[base + j] = orig[s1 + j] * (1 - .14 * a) + c1b[j] * (.14 * a);
        dst[base + 3] = orig[base + 3] + (orig[s1 + 3] - orig[base + 3]) * a;
      } else if (i === 44) {
        const ph = clock * u.e0[1] * 3.8, fy = y / h * (p.freq || 18);
        const off = u.e0[0] * a / sx;
        const sR = idx(x + Math.sin(fy + ph + .55) * off, y);
        const sG = idx(x + Math.sin(fy + ph) * off * .45, y);
        const sB = idx(x + Math.sin(fy + ph - .55) * off, y);
        dst[base] = orig[base] + (orig[sR] - orig[base]) * a;
        dst[base + 1] = orig[base + 1] + (orig[sG + 1] - orig[base + 1]) * a;
        dst[base + 2] = orig[base + 2] + (orig[sB + 2] - orig[base + 2]) * a;
        dst[base + 3] = Math.max(orig[base + 3], orig[sR + 3], orig[sG + 3], orig[sB + 3]);
      } else if (i === 45) {
        const lum = (orig[base] * .2126 + orig[base + 1] * .7152 + orig[base + 2] * .0722) / 255;
        const sp = Math.max(3, scale * 4.2);
        const hat = Math.sin((X + Y) / sp * 3.14159) > .6 && lum < .75 ? .4 : 0;
        for (let j = 0; j < 3; j++) {
          const mv = (c2b[j] * .28 + orig[base + j] * .72) * (1 - hat) + c1b[j] * hat;
          dst[base + j] = orig[base + j] + (mv - orig[base + j]) * a;
        }
      } else if (i === 46) {
        const dx = Math.round(cA * Math.max(1, scale / sx)), dy = Math.round(sA * Math.max(1, scale / sy));
        const sA1 = idx(x - dx, y - dy), sB1 = idx(x + dx, y + dy);
        const lA = (orig[sA1] * .2126 + orig[sA1 + 1] * .7152 + orig[sA1 + 2] * .0722) / 255;
        const lB = (orig[sB1] * .2126 + orig[sB1 + 1] * .7152 + orig[sB1 + 2] * .0722) / 255;
        const rel = Math.max(0, Math.min(1, .5 + (lB - lA) * 3.2));
        for (let j = 0; j < 3; j++) {
          const mv = c1b[j] * (.35 + rel * 1.1) * (1 - u.e0[0]) + rel * 255 * u.e0[0];
          dst[base + j] = orig[base + j] + (Math.max(0, Math.min(255, mv)) - orig[base + j]) * a;
        }
      } else if (i === 47) {
        const thr = Math.max(.05, Math.min(.95, u.e0[0])) * 255;
        for (let j = 0; j < 3; j++) {
          const v = orig[base + j];
          const mv = v > thr ? (255 - v) : v;
          dst[base + j] = v + (mv - v) * a;
        }
      } else if (i === 48) {
        const blk = Math.max(2, scale / sx);
        const s = idx((Math.floor(x / blk) + .5) * blk, (Math.floor(y / blk) + .5) * blk);
        const lum = (orig[s] * .2126 + orig[s + 1] * .7152 + orig[s + 2] * .0722) / 255;
        const pals = [
          [[15, 56, 15], [48, 98, 48], [139, 172, 15], [155, 188, 15]],
          [[26, 13, 5], [115, 56, 10], [217, 128, 20], [255, 219, 107]],
          [[10, 20, 51], [31, 87, 148], [77, 184, 230], [219, 247, 255]],
          [[13, 13, 15], [82, 82, 89], [173, 173, 179], [242, 240, 232]],
        ];
        const pal = pals[Math.min(3, Math.max(0, Math.round(u.e0[0])))];
        const col = pal[lum < .25 ? 0 : lum < .52 ? 1 : lum < .78 ? 2 : 3];
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (col[j] - orig[base + j]) * a;
      } else if (i === 49) {
        const beat = Math.sin(clock * u.e0[0] * Math.PI) * .5 + .5;
        const z = 1 + u.e0[1] * .08 * beat * a;
        const zx = (p.cx + (x / w - p.cx) / z) * w, zy = (p.cy + (y / h - p.cy) / z) * h;
        const s = idx(zx, zy), rDist = Math.sqrt(rr);
        const vig = Math.max(0, Math.min(1, (rDist - .32) / .73)) * (.28 + .42 * beat) * u.e0[1] * a;
        for (let j = 0; j < 3; j++) dst[base + j] = orig[s + j] + (c1b[j] - orig[s + j]) * vig;
      } else if (i === 50) {
        const L = idx(x - 1, y), R = idx(x + 1, y), T = idx(x, y - 1), B = idx(x, y + 1);
        for (let j = 0; j < 3; j++) {
          const avg = orig[base + j] * .36 + (orig[L + j] + orig[R + j] + orig[T + j] + orig[B + j]) * .16;
          dst[base + j] = orig[base + j] + (avg * (.9 + .1 * (c1b[j] / 255)) - orig[base + j]) * a;
        }
      } else if (i === 51) {
        const L = idx(x - 1, y), R = idx(x + 1, y), T = idx(x, y - 1), B = idx(x, y + 1);
        const edge = Math.min(1, Math.hypot(orig[L + 1] - orig[R + 1], orig[T + 1] - orig[B + 1]) / 85 * u.e0[0]);
        for (let j = 0; j < 3; j++) {
          const mv = c1b[j] * (1 - edge) + c2b[j] * edge;
          dst[base + j] = orig[base + j] + (mv - orig[base + j]) * a;
        }
      } else if (i === 52) {
        const L = idx(x - 1, y), R = idx(x + 1, y), T = idx(x, y - 1), B = idx(x, y + 1);
        const edge = Math.min(1, Math.hypot(orig[L + 1] - orig[R + 1], orig[T + 1] - orig[B + 1]) / 90 * u.e0[0]);
        const t = x / w;
        for (let j = 0; j < 3; j++) {
          const nc = c1b[j] * (1 - t) + c2b[j] * t;
          const mv = Math.min(255, orig[base + j] * u.e0[1] + nc * edge * 1.25);
          dst[base + j] = orig[base + j] + (mv - orig[base + j]) * a;
        }
      } else if (i === 53) {
        const thr = u.e0[0] * 255;
        let hi = 0;
        for (let k = -4; k <= 4; k++) {
          const s = idx(x + k * 6, y);
          const l = orig[s] * .2126 + orig[s + 1] * .7152 + orig[s + 2] * .0722;
          if (l > thr) hi += (l - thr) / Math.max(10, 255 - thr) * (1 - Math.abs(k) / 5);
        }
        for (let j = 0; j < 3; j++) dst[base + j] = Math.min(255, orig[base + j] + c1b[j] * hi * .25 * u.e0[1] * a);
      } else if (i === 54) {
        const ed = Math.max(Math.abs(x / w - .5), Math.abs(y / h - .5)) * 2;
        const m = Math.max(0, Math.min(1, (ed - (1 - u.e0[0] * .65)) / .5));
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (c1b[j] - orig[base + j]) * m * .7 * a;
      } else if (i === 55) {
        const r = orig[base], gg = orig[base + 1], b = orig[base + 2];
        const ir = [Math.min(255, gg * 1.48 + r * .25), Math.min(255, r * .72 + gg * .18), Math.min(255, b * .48 + r * .22)];
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (ir[j] - orig[base + j]) * a;
      } else if (i === 56) {
        const pitch = Math.max(3, scale / sx), cx = (Math.floor(x / pitch) + .5) * pitch, cy = (Math.floor(y / pitch) + .5) * pitch;
        const s = idx(cx, cy), d = Math.hypot((x - cx) / pitch, (y - cy) / pitch);
        const on = d < .38 ? 1 : .08;
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (orig[s + j] * on - orig[base + j]) * a;
      } else if (i === 57) {
        const fi = Math.floor(clock * 18), jx = Math.sin(fi * 7.3) * 3 * u.e0[0] * a, jy = Math.cos(fi * 5.1) * 3 * u.e0[0] * a;
        const s = idx(x + jx, y + jy), fl = .94 + .06 * Math.sin(fi * 17.3);
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (orig[s + j] * fl - orig[base + j]) * a;
      } else if (i === 58) {
        const dx = du * 1.777778, dy = dv, rad = Math.hypot(dx, dy);
        const theta = Math.atan2(dy, dx) + Math.sin(rad * (u.e0[0] || 4.5) * 2.0 - clock * (u.e0[1] || 0.85) * 3.0) * 0.35 * a;
        const rx = (p.cx + Math.cos(theta) * rad / 1.777778) * w, ry = (p.cy + Math.sin(theta) * rad) * h;
        const off = Math.max(2, 16 * a / sx);
        const sR = idx(rx - off, ry), sG = idx(rx, ry), sB = idx(rx + off, ry);
        dst[base] = orig[base] + (orig[sR] - orig[base]) * a;
        dst[base + 1] = orig[base + 1] + (orig[sG + 1] - orig[base + 1]) * a;
        dst[base + 2] = orig[base + 2] + (orig[sB + 2] - orig[base + 2]) * a;
      } else if (i === 59) {
        const lum = (orig[base] * .2126 + orig[base + 1] * .7152 + orig[base + 2] * .0722) / 255;
        const tone = lum > .72 ? .96 : lum > .42 ? ((Math.floor(X / 8) + Math.floor(Y / 8)) % 2 ? .92 : .24) : lum > .18 ? .25 : .06;
        for (let j = 0; j < 3; j++) dst[base + j] = orig[base + j] + (c2b[j] * tone - orig[base + j]) * a;
      }
    }
    g.putImageData(buf, 0, 0);
  }

  MW.Features.Stage.LensShaders = { MODES, UNIFORMS, VERTEX, FRAGMENT, FRAG_HEADER, FRAG_FOOTER, MODE_SNIPPETS, hexToVec3, packUniforms, software };
})();
