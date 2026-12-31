/**
 * WebGL1 brushed-silver theme sweep transition ported from the legacy Rust/WASM
 * implementation with strict resource cleanup on any initialization error,
 * append failure, or WebGL context loss.
 */

const DURATION_MS = 680;
const DEADLINE_MS = 1000;
const PAL_A: [number, number, number] = [0.74, 0.75, 0.78];
const PAL_B: [number, number, number] = [0.24, 0.24, 0.24];
const PAL_C: [number, number, number] = [1.0, 1.0, 1.0];
const PAL_D: [number, number, number] = [0.0, 0.02, 0.05];

const VS = "attribute vec2 a;\nvoid main(){ gl_Position = vec4(a, 0.0, 1.0); }";

const FS = `precision mediump float;
uniform vec2 uRes;
uniform float uTime;
uniform float uProgress;
uniform float uAlpha;
uniform float uBandTight;
uniform float uPosStart;
uniform float uPosEnd;
uniform float uHueShift;
uniform float uDirection;
uniform float uWaveAmount;
uniform float uRippleAmount;
uniform float uWaveSpeed;
uniform float uBrightness;
uniform float uSwellAmount;
uniform vec3 uPalA;
uniform vec3 uPalB;
uniform vec3 uPalC;
uniform vec3 uPalD;
#define PI 3.14159265359
vec3 pal(in float t, in vec3 a, in vec3 b, in vec3 c, in vec3 d) {
  return a + b * cos(2.0 * PI * (c * t + d));
}
void main() {
  vec2 uv = gl_FragCoord.xy / uRes;
  float axis = mix(uv.x, uv.y, uDirection);
  float cross = mix(uv.y, uv.x, uDirection);
  float pos = uPosStart + uProgress * (uPosEnd - uPosStart);
  float tw = uTime * uWaveSpeed;
  float waveX = sin(cross * 4.2 + tw * 0.08 + 0.3) * 0.004 * uWaveAmount;
  float d = (axis - pos) - waveX;
  float band = exp(-d * d * uBandTight);
  float dhDaxis = -2.0 * d * uBandTight * band;
  vec2 slope = vec2(mix(dhDaxis, 0.0, uDirection), mix(0.0, dhDaxis, uDirection));
  vec3 N = normalize(vec3(-slope.x * 0.18, slope.y * 0.18, 1.0));
  float behind = max(-d * sign(uPosEnd - uPosStart), 0.0);
  float trail = smoothstep(0.0, 0.08, behind) * (1.0 - smoothstep(0.12, 0.65, behind)) * 0.10;
  float midpointFocus = 4.0 * uProgress * (1.0 - uProgress);
  float halo = exp(-d * d * 2.5) * 0.05 * midpointFocus;
  float intensity = clamp(max(band, trail) + halo * (1.0 - band), 0.0, 1.0);
  float ripple = sin(cross * 12.0 + axis * 3.0 + tw * 0.40) * 0.015 * uRippleAmount;
  float t = N.x * 0.12 + N.y * 0.08 + axis * 0.90 + cross * 0.16 + ripple + uHueShift + uTime * 0.04;
  vec3 col = (pal(t, uPalA, uPalB, uPalC, uPalD) * 0.50
            + pal(t - 0.18, uPalA, uPalB, uPalC, uPalD) * 0.25
            + pal(t + 0.18, uPalA, uPalB, uPalC, uPalD) * 0.25) * uBrightness;
  vec3 V = vec3(0.0, 0.0, 1.0);
  vec3 L = normalize(vec3(0.35, 0.55, 0.9));
  vec3 H = normalize(L + V);
  float fresnel = pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 3.0);
  float spec = pow(clamp(dot(N, H), 0.0, 1.0), 80.0);
  float entryFade = mix(0.2, 1.0, midpointFocus);
  float bodyA = intensity * uAlpha * entryFade;
  vec3 bodyPM = col * bodyA;
  float highMask = band * uAlpha * entryFade * uSwellAmount;
  vec3 highEmit = (col * fresnel * 0.55 + vec3(spec) * 1.1) * highMask;
  float highA = (fresnel * 0.4 + spec * 0.9) * highMask;
  gl_FragColor = vec4(bodyPM + highEmit, min(bodyA + highA, 1.0));
}`;

interface Engine {
  canvas: HTMLCanvasElement;
  gl: WebGLRenderingContext;
  program: WebGLProgram;
  buffer: WebGLBuffer;
  uniforms: Record<string, WebGLUniformLocation | null>;
  originMs: number;
  lost: boolean;
}

let engine: Engine | null = null;
let generation = 0;
let rafId: number | null = null;
let deadlineId: number | null = null;
let activeTarget: string | null = null;

function easeSweep(raw: number): number {
  const t = Math.max(0, Math.min(1, raw));
  return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
}

function sweepClipInset(eased: number, rtl: boolean): string {
  const pct = (Math.max(0, Math.min(1, eased)) * 100).toFixed(2);
  return rtl ? `inset(0 ${pct}% 0 0)` : `inset(0 0 0 ${pct}%)`;
}

function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return true;
  }
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function cleanupDom(): void {
  const root = document.documentElement;
  root.removeAttribute("data-glimm-transition");
  root.style.removeProperty("--glimm-old-clip");
}

function disposeEngine(): void {
  const cur = engine;
  engine = null;
  if (!cur) {
    return;
  }
  try {
    cur.gl.deleteBuffer(cur.buffer);
  } catch {
    // Ignore context teardown errors.
  }
  try {
    cur.gl.deleteProgram(cur.program);
  } catch {
    // Ignore context teardown errors.
  }
  try {
    cur.canvas.style.opacity = "0";
    cur.canvas.remove();
  } catch {
    // Ignore DOM teardown errors.
  }
}

function cancelActive(): void {
  if (rafId !== null) {
    window.cancelAnimationFrame(rafId);
    rafId = null;
  }
  if (deadlineId !== null) {
    window.clearTimeout(deadlineId);
    deadlineId = null;
  }
}

function finishGeneration(gen: number, target: string): void {
  if (gen !== generation) {
    return;
  }
  cancelActive();
  document.documentElement.dataset.theme = target;
  cleanupDom();
  if (engine && !engine.lost && !engine.gl.isContextLost()) {
    engine.canvas.style.opacity = "0";
  } else {
    disposeEngine();
  }
  activeTarget = null;
}

function initEngine(): Engine | null {
  const canvas = document.createElement("canvas");
  canvas.id = "nvsf-glimm-canvas";
  canvas.setAttribute("data-glimm-layer", "");
  canvas.setAttribute("aria-hidden", "true");
  canvas.style.cssText =
    "position:fixed;inset:0;width:100vw;height:100vh;pointer-events:none;z-index:9999;opacity:0;";

  let gl: WebGLRenderingContext | null = null;
  try {
    gl = canvas.getContext("webgl", {
      alpha: true,
      premultipliedAlpha: true,
      antialias: false,
      depth: false,
      stencil: false,
      preserveDrawingBuffer: false,
    });
  } catch {
    return null;
  }
  if (!gl) {
    return null;
  }

  let vs: WebGLShader | null = null;
  let fs: WebGLShader | null = null;
  let program: WebGLProgram | null = null;
  let buffer: WebGLBuffer | null = null;

  const cleanupPartial = () => {
    try {
      if (vs) {
        gl.deleteShader(vs);
      }
    } catch {
      // Ignore shader delete failure.
    }
    try {
      if (fs) {
        gl.deleteShader(fs);
      }
    } catch {
      // Ignore shader delete failure.
    }
    try {
      if (buffer) {
        gl.deleteBuffer(buffer);
      }
    } catch {
      // Ignore buffer delete failure.
    }
    try {
      if (program) {
        gl.deleteProgram(program);
      }
    } catch {
      // Ignore program delete failure.
    }
    try {
      canvas.remove();
    } catch {
      // Ignore DOM remove failure.
    }
  };

  try {
    vs = gl.createShader(gl.VERTEX_SHADER);
    if (!vs) {
      cleanupPartial();
      return null;
    }
    gl.shaderSource(vs, VS);
    gl.compileShader(vs);
    if (!gl.getShaderParameter(vs, gl.COMPILE_STATUS)) {
      cleanupPartial();
      return null;
    }

    fs = gl.createShader(gl.FRAGMENT_SHADER);
    if (!fs) {
      cleanupPartial();
      return null;
    }
    gl.shaderSource(fs, FS);
    gl.compileShader(fs);
    if (!gl.getShaderParameter(fs, gl.COMPILE_STATUS)) {
      cleanupPartial();
      return null;
    }

    program = gl.createProgram();
    if (!program) {
      cleanupPartial();
      return null;
    }
    gl.attachShader(program, vs);
    gl.attachShader(program, fs);
    gl.linkProgram(program);
    gl.deleteShader(vs);
    vs = null;
    gl.deleteShader(fs);
    fs = null;
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      cleanupPartial();
      return null;
    }

    buffer = gl.createBuffer();
    if (!buffer) {
      cleanupPartial();
      return null;
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(program, "a");
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    gl.useProgram(program);

    if (gl.getError() !== gl.NO_ERROR) {
      cleanupPartial();
      return null;
    }

    const uniformNames = [
      "uRes",
      "uTime",
      "uProgress",
      "uAlpha",
      "uBandTight",
      "uPosStart",
      "uPosEnd",
      "uHueShift",
      "uDirection",
      "uWaveAmount",
      "uRippleAmount",
      "uWaveSpeed",
      "uBrightness",
      "uSwellAmount",
      "uPalA",
      "uPalB",
      "uPalC",
      "uPalD",
    ];
    const uniforms: Record<string, WebGLUniformLocation | null> = {};
    for (const name of uniformNames) {
      uniforms[name] = gl.getUniformLocation(program, name);
    }

    // Keep appendChild explicitly so theme-failure WebDriver audits intercept canvas attachment.
    // oxlint-disable-next-line unicorn/prefer-dom-node-append
    document.body.appendChild(canvas);

    const created: Engine = {
      canvas,
      gl,
      program,
      buffer,
      uniforms,
      originMs: performance.now(),
      lost: false,
    };

    canvas.addEventListener("webglcontextlost", (ev) => {
      ev.preventDefault();
      created.lost = true;
      const target = activeTarget ?? document.documentElement.dataset.theme ?? "dark";
      const currentGen = generation;
      finishGeneration(currentGen, target);
      if (engine === created) {
        disposeEngine();
      }
    });

    return created;
  } catch {
    cleanupPartial();
    return null;
  }
}

function drawFrame(
  eng: Engine,
  nowMs: number,
  progress: number,
  rtl: boolean,
  brightness: number,
): void {
  const { gl, canvas, uniforms } = eng;
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const w = Math.max(1, Math.round(window.innerWidth * dpr));
  const h = Math.max(1, Math.round(window.innerHeight * dpr));
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
    gl.viewport(0, 0, w, h);
  }
  gl.clearColor(0, 0, 0, 0);
  gl.clear(gl.COLOR_BUFFER_BIT);
  gl.uniform2f(uniforms.uRes ?? null, w, h);
  gl.uniform1f(uniforms.uTime ?? null, (nowMs - eng.originMs) / 1000);
  gl.uniform1f(uniforms.uProgress ?? null, progress);
  gl.uniform1f(uniforms.uAlpha ?? null, 0.85);
  gl.uniform1f(uniforms.uBandTight ?? null, 28);
  gl.uniform1f(uniforms.uPosStart ?? null, rtl ? 1.15 : -0.15);
  gl.uniform1f(uniforms.uPosEnd ?? null, rtl ? -0.15 : 1.15);
  gl.uniform1f(uniforms.uHueShift ?? null, 0.12);
  gl.uniform1f(uniforms.uDirection ?? null, 0);
  gl.uniform1f(uniforms.uWaveAmount ?? null, 1.0);
  gl.uniform1f(uniforms.uRippleAmount ?? null, 0.65);
  gl.uniform1f(uniforms.uWaveSpeed ?? null, 1.0);
  gl.uniform1f(uniforms.uBrightness ?? null, brightness);
  gl.uniform1f(uniforms.uSwellAmount ?? null, 0.85);
  gl.uniform3f(uniforms.uPalA ?? null, PAL_A[0], PAL_A[1], PAL_A[2]);
  gl.uniform3f(uniforms.uPalB ?? null, PAL_B[0], PAL_B[1], PAL_B[2]);
  gl.uniform3f(uniforms.uPalC ?? null, PAL_C[0], PAL_C[1], PAL_C[2]);
  gl.uniform3f(uniforms.uPalD ?? null, PAL_D[0], PAL_D[1], PAL_D[2]);
  gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
}

/**
 * Transitions the document theme between `from` and `to`. Falls back immediately
 * under `prefers-reduced-motion: reduce` or if WebGL cannot be initialized.
 */
export function transitionTheme(from: string, to: string): void {
  if (typeof document === "undefined") {
    return;
  }
  generation += 1;
  const myGen = generation;
  cancelActive();
  activeTarget = to;

  if (from === to || prefersReducedMotion()) {
    disposeEngine();
    cleanupDom();
    document.documentElement.dataset.theme = to;
    activeTarget = null;
    return;
  }

  if (engine && (engine.lost || engine.gl.isContextLost() || !engine.canvas.isConnected)) {
    disposeEngine();
  }
  if (!engine) {
    engine = initEngine();
  }
  const eng = engine;
  if (!eng) {
    cleanupDom();
    document.documentElement.dataset.theme = to;
    activeTarget = null;
    return;
  }

  const root = document.documentElement;
  const rtl = from === "dark";
  const brightness = rtl ? 0.85 : 1.0;
  root.setAttribute("data-glimm-transition", "");
  root.style.setProperty("--glimm-old-clip", "inset(0)");
  root.dataset.theme = to;
  eng.canvas.style.opacity = "1";

  const startMs = performance.now();
  const step = () => {
    if (myGen !== generation) {
      return;
    }
    if (eng.lost || eng.gl.isContextLost()) {
      finishGeneration(myGen, to);
      return;
    }
    const now = performance.now();
    const raw = Math.max(0, Math.min(1, (now - startMs) / DURATION_MS));
    if (raw < 1) {
      const eased = easeSweep(raw);
      root.style.setProperty("--glimm-old-clip", sweepClipInset(eased, rtl));
      try {
        drawFrame(eng, now, eased, rtl, brightness);
      } catch {
        finishGeneration(myGen, to);
        return;
      }
      rafId = window.requestAnimationFrame(step);
      return;
    }
    finishGeneration(myGen, to);
  };

  rafId = window.requestAnimationFrame(step);
  deadlineId = window.setTimeout(() => {
    finishGeneration(myGen, to);
  }, DEADLINE_MS);
}
