// One job: the GLSL of the galaxy's bodies, glows and hazes. Colours arrive as the
// theme writes them and leave unconverted.

export const bodyVertex = /* glsl */`
attribute vec3 aColor;
attribute float aPulse;
attribute float aDim;
uniform float uTime;
varying vec3 vColor;
varying vec3 vNormal;
varying vec3 vView;
varying float vDim;
void main() {
  float swell = 1.0 + aPulse * 0.14 * sin(uTime * 3.2);
  vec4 view = modelViewMatrix * instanceMatrix * vec4(position * swell, 1.0);
  vNormal = normalize(normalMatrix * mat3(instanceMatrix) * normal);
  vView = -view.xyz;
  vColor = aColor;
  vDim = aDim;
  gl_Position = projectionMatrix * view;
}`

export const bodyFragment = /* glsl */`
uniform vec3 uSky;
uniform float uSun;
uniform float uLight;
varying vec3 vColor;
varying vec3 vNormal;
varying vec3 vView;
varying float vDim;
void main() {
  vec3 n = normalize(vNormal);
  vec3 v = normalize(vView);
  vec3 key = normalize(vec3(-0.45, 0.65, 0.6));
  float lit = dot(n, key) * 0.5 + 0.5;
  float rim = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 2.4);
  float spec = pow(max(dot(n, normalize(key + v)), 0.0), 38.0);
  vec3 shade = mix(vColor * 0.22, vColor * 0.55, uLight);
  vec3 planet = mix(shade, vColor, lit * lit) + vec3(spec * 0.28) + mix(vColor, vec3(1.0), 0.4) * rim * 0.42;
  // A sun gives its own light: pale at the heart, its colour at the edge.
  vec3 heart = mix(vColor, vec3(1.0), mix(0.72, 0.5, uLight));
  vec3 sun = mix(heart, vColor, smoothstep(0.0, 0.85, rim + (1.0 - lit) * 0.25));
  vec3 colour = mix(planet, sun, uSun);
  gl_FragColor = vec4(mix(colour, uSky, vDim * 0.86), 1.0);
}`

export const glowVertex = /* glsl */`
attribute vec3 aColor;
attribute float aSize;
attribute float aShape;
attribute float aPulse;
attribute float aAlpha;
uniform float uTime;
uniform float uScale;
varying vec3 vColor;
varying float vShape;
varying float vAlpha;
void main() {
  vec4 view = modelViewMatrix * vec4(position, 1.0);
  float beat = 0.5 + 0.5 * sin(uTime * 3.2);
  gl_PointSize = aSize * (1.0 + aPulse * 0.35 * beat) * uScale / max(-view.z, 0.1);
  vColor = aColor;
  vShape = aShape;
  vAlpha = aAlpha * (1.0 - aPulse * 0.4 * (1.0 - beat));
  gl_Position = projectionMatrix * view;
}`

export const glowFragment = /* glsl */`
varying vec3 vColor;
varying float vShape;
varying float vAlpha;
void main() {
  float d = length(gl_PointCoord - 0.5) * 2.0;
  float a;
  if (vShape < 0.5) a = pow(max(1.0 - d, 0.0), 2.2);
  else if (vShape < 1.5) a = smoothstep(0.06, 0.015, abs(d - 0.9));
  else {
    // A broken ring: something that should be there is not.
    float turn = atan(gl_PointCoord.y - 0.5, gl_PointCoord.x - 0.5);
    a = smoothstep(0.11, 0.03, abs(d - 0.84)) * step(0.45, fract(turn * 1.2732));
  }
  if (a * vAlpha < 0.004) discard;
  gl_FragColor = vec4(vColor, a * vAlpha);
}`

export const hazeVertex = /* glsl */`
varying vec2 vUv;
void main() {
  vUv = uv;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}`

export const hazeFragment = /* glsl */`
uniform vec3 uColor;
uniform float uAlpha;
varying vec2 vUv;
void main() {
  float d = length(vUv - 0.5) * 2.0;
  gl_FragColor = vec4(uColor, pow(max(1.0 - d, 0.0), 1.7) * uAlpha);
}`
