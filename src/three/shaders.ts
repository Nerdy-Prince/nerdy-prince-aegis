// GLSL sources kept as strings so the build needs no loader plugin.

export const SUNBURST_VERT = /* glsl */ `
  varying vec2 vUv;
  void main() {
    vUv = uv;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }
`;

export const SUNBURST_FRAG = /* glsl */ `
  precision highp float;
  varying vec2 vUv;
  uniform float uTime;
  uniform vec2 uResolution;
  uniform vec3 uGold;
  uniform vec3 uRed;

  void main() {
    vec2 p = vUv * 2.0 - 1.0;
    p.x *= uResolution.x / max(uResolution.y, 1.0);
    float r = length(p);
    float a = atan(p.y, p.x);

    float rays = pow(0.5 + 0.5 * cos(a * 24.0 + uTime * 0.05), 9.0);
    float rays2 = pow(0.5 + 0.5 * cos(a * 12.0 - uTime * 0.03), 26.0);
    float ring = smoothstep(0.03, 0.0, abs(r - 0.64));
    float halo = smoothstep(1.5, 0.15, r);

    vec3 col = uGold * (rays * 0.30 + rays2 * 0.24) + uRed * (rays2 * 0.34 + ring * 0.5);
    float alpha = (rays * 0.32 + rays2 * 0.20 + ring * 0.55) * halo;
    gl_FragColor = vec4(col, clamp(alpha, 0.0, 1.0));
  }
`;

export const GRILLE_VERT = /* glsl */ `
  varying vec2 vUv;
  varying vec3 vNormal;
  varying vec3 vView;
  void main() {
    vUv = uv;
    vNormal = normalize(normalMatrix * normal);
    vec4 world = modelViewMatrix * vec4(position, 1.0);
    vView = -world.xyz;
    gl_Position = projectionMatrix * world;
  }
`;

export const GRILLE_FRAG = /* glsl */ `
  precision highp float;
  varying vec2 vUv;
  varying vec3 vNormal;
  varying vec3 vView;
  uniform float uTime;
  uniform vec3 uGold;
  uniform vec3 uRed;

  void main() {
    float slat = smoothstep(0.42, 1.0, cos(vUv.y * 92.0) * 0.5 + 0.5);
    float fres = pow(1.0 - abs(dot(normalize(vNormal), normalize(vView))), 3.0);
    float pulse = 0.72 + 0.28 * sin(uTime * 2.1);
    vec3 col = mix(uRed, uGold, clamp(fres * 0.85 + 0.15, 0.0, 1.0));
    float alpha = slat * 0.42 + fres * 0.4;
    gl_FragColor = vec4(col * (slat * 1.15 + fres * 0.9) * pulse, alpha);
  }
`;

export const POST_VERT = /* glsl */ `
  varying vec2 vUv;
  void main() {
    vUv = uv;
    gl_Position = vec4(position.xy, 0.0, 1.0);
  }
`;

export const POST_FRAG = /* glsl */ `
  precision highp float;
  varying vec2 vUv;
  uniform sampler2D tDiffuse;
  uniform float uTime;
  uniform float uGlitch;
  uniform float uScan;
  uniform float uGrain;
  uniform float uAberration;
  uniform float uVignette;
  uniform vec2 uResolution;

  float rand(vec2 co) {
    return fract(sin(dot(co, vec2(12.9898, 78.233))) * 43758.5453);
  }

  void main() {
    vec2 uv = vUv;
    float glitch = uGlitch;

    float slice = step(0.86, rand(vec2(floor(uv.y * 26.0), floor(uTime * 14.0)))) * glitch;
    uv.x += (rand(vec2(floor(uv.y * 26.0), uTime)) - 0.5) * 0.09 * slice;
    uv.x += (rand(vec2(uv.y, uTime)) - 0.5) * 0.03 * glitch;

    float ab = uAberration + glitch * 0.7;
    vec2 dir = normalize(vec2(0.62, 0.78));
    vec3 col;
    col.r = texture2D(tDiffuse, uv + dir * 0.0026 * ab).r;
    col.g = texture2D(tDiffuse, uv).g;
    col.b = texture2D(tDiffuse, uv - dir * 0.0026 * ab).b;

    float scan = 1.0 - uScan * 0.30 * (0.5 + 0.5 * sin(uv.y * uResolution.y * 1.6 + uTime * 9.0));
    col *= scan;

    float grain = (rand(uv * uResolution + fract(uTime) * 91.0) - 0.5) * uGrain * 0.10;
    col += grain;

    float vignette = smoothstep(0.52, 0.98, distance(uv, vec2(0.5)));
    col *= 1.0 - vignette * uVignette;

    gl_FragColor = vec4(col, 1.0);
  }
`;
