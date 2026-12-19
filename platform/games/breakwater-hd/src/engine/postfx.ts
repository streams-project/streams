export interface PostFxParams {
  timeSec: number;
  radioIntensity: number; // 0..1
  glitch: number; // 0..1
  bloomStrength: number; // 0..1
  gradeTint: [number, number, number];
  waterRect: [number, number, number, number]; // normalized [u0, v0, u1, v1], all 0 if none
  vignette: number;
  grain: number;
  flashback?: number; // 0..1 warm sunlit Callum memory flashback
}

const VERT_SRC = `#version 300 es
precision highp float;
in vec2 aPos;
out vec2 vUv;
void main() {
  vUv = aPos * 0.5 + 0.5;
  vUv.y = 1.0 - vUv.y;
  gl_Position = vec4(aPos, 0.0, 1.0);
}
`;

const FRAG_SRC = `#version 300 es
precision highp float;

uniform sampler2D uScene;
uniform vec2 uRes;
uniform float uTime;
uniform float uRadioIntensity;
uniform float uGlitch;
uniform float uBloomStrength;
uniform vec3 uGradeTint;
uniform vec4 uWaterRect;
uniform float uVignette;
uniform float uGrain;
uniform float uFlashback;

in vec2 vUv;
out vec4 fragColor;

float hash12(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}

vec3 sampleScene(vec2 uv) {
  return texture(uScene, clamp(uv, vec2(0.001), vec2(0.999))).rgb;
}

void main() {
  vec2 uv = vUv;

  // 1. Animated water ripple distortion strictly inside uWaterRect
  if (uWaterRect.z > uWaterRect.x && uWaterRect.w > uWaterRect.y) {
    if (uv.x >= uWaterRect.x && uv.x <= uWaterRect.z && uv.y >= uWaterRect.y && uv.y <= uWaterRect.w) {
      float depth = (uv.y - uWaterRect.y) / max(0.001, uWaterRect.w - uWaterRect.y);
      float wave = sin(uv.y * 120.0 + uTime * 3.8 + sin(uv.x * 26.0 + uTime * 1.3)) * 0.0016 * (0.3 + depth);
      uv.x += wave;
    }
  }

  // 2. Analog VHS head-switching rewind: horizontal sync S-curve shear + rolling static snow bands
  float vhsSnow = 0.0;
  if (uGlitch > 0.01) {
    float syncShear = sin(uv.y * 18.0 + uTime * 22.0) * 0.018 * uGlitch;
    uv.x += syncShear;

    float b1 = exp(-pow((fract(uv.y + uTime * 0.42) - 0.22) * 26.0, 2.0));
    float b2 = exp(-pow((fract(uv.y - uTime * 0.28) - 0.68) * 32.0, 2.0));
    float bandMask = clamp(b1 + b2, 0.0, 1.0) * uGlitch;
    if (bandMask > 0.03) {
      float tear = (hash12(vec2(floor(uv.y * 240.0), floor(uTime * 30.0))) - 0.5) * 0.045 * bandMask;
      uv.x += tear;
      vhsSnow = hash12(uv * uRes + vec2(uTime * 913.0, uTime * 417.0)) * bandMask * 0.48;
    }
  }

  // 3. Radial & radio/VHS RGB magenta-cyan chromatic fringing
  vec2 centerDelta = uv - vec2(0.5);
  float dist = length(centerDelta);
  float caAmt = (0.0004 + uRadioIntensity * 0.0022 + uGlitch * 0.0085) * (0.35 + dist);
  vec2 caDir = dist > 0.0001 ? normalize(centerDelta) * caAmt : vec2(0.0);

  float r = sampleScene(uv + caDir).r;
  float g = sampleScene(uv).g;
  float b = sampleScene(uv - caDir).b;
  vec3 col = mix(vec3(r, g, b), vec3(0.76, 0.84, 0.92) * (0.55 + vhsSnow), clamp(vhsSnow, 0.0, 0.65));

  // 4. Soft luminous bloom extraction on lamps, lantern, bonfire & rifts
  vec2 texel = 1.0 / uRes;
  vec3 bloom = vec3(0.0);
  vec2 offsets[4] = vec2[4](
    vec2(-2.2, -1.6),
    vec2(2.2, -1.6),
    vec2(-2.2, 1.6),
    vec2(2.2, 1.6)
  );
  for (int i = 0; i < 4; i++) {
    vec3 s = sampleScene(uv + offsets[i] * texel * 2.4);
    float luma = dot(s, vec3(0.2126, 0.7152, 0.0722));
    bloom += max(vec3(0.0), s - vec3(0.56)) * smoothstep(0.50, 0.92, luma);
  }
  col += bloom * (0.24 * uBloomStrength * (1.0 + uRadioIntensity * 0.35));

  // 5. Nocturnal, possession & golden memory flashback color grading
  vec3 graded = mix(col, col * uGradeTint * 1.16, 0.22 + uRadioIntensity * 0.14 + uFlashback * 0.42);
  if (uFlashback > 0.01) {
    // Warm sunlit sepia-apricot overexposure + soft dreamy edge bloom
    vec3 sunLift = vec3(0.11, 0.065, 0.022) * uFlashback;
    float edgeGlow = smoothstep(0.32, 0.88, dist) * uFlashback;
    graded = graded + sunLift + vec3(0.30, 0.20, 0.09) * edgeGlow;
  }
  if (uRadioIntensity > 0.05) {
    float scan = sin(uv.y * uRes.y * 0.35 + uTime * 8.0) * 0.008 * uRadioIntensity;
    graded += vec3(-0.008, 0.024, 0.036) * uRadioIntensity + scan;
  }

  // 6. Subtle 35mm analog film grain (unifies backgrounds, sprites & lighting)
  float n = hash12(uv * uRes + vec2(fract(uTime * 19.7) * 513.0, fract(uTime * 13.3) * 317.0));
  graded += (n - 0.5) * uGrain;

  // 7. Gentle nocturnal vignette
  float vig = smoothstep(0.86, 0.22, dist);
  graded *= mix(1.0 - uVignette, 1.0, vig);

  fragColor = vec4(clamp(graded, 0.0, 1.0), 1.0);
}
`;

export class PostFxPipeline {
  public readonly backend: 'webgl2' | 'canvas2d';
  private glCanvas: HTMLCanvasElement;
  private gl: WebGL2RenderingContext | null = null;
  private program: WebGLProgram | null = null;
  private texture: WebGLTexture | null = null;
  private vao: WebGLVertexArrayObject | null = null;
  private uniforms: Record<string, WebGLUniformLocation | null> = {};
  private width: number;
  private height: number;

  constructor(width: number, height: number) {
    this.width = width;
    this.height = height;
    this.glCanvas = document.createElement('canvas');
    this.glCanvas.width = width;
    this.glCanvas.height = height;

    const gl = this.glCanvas.getContext('webgl2', {
      alpha: false,
      antialias: false,
      depth: false,
      stencil: false,
      preserveDrawingBuffer: true,
    });

    if (gl && this.initProgram(gl)) {
      this.gl = gl;
      this.backend = 'webgl2';
    } else {
      this.backend = 'canvas2d';
    }
  }

  private compileShader(gl: WebGL2RenderingContext, type: number, src: string): WebGLShader | null {
    const sh = gl.createShader(type);
    if (!sh) return null;
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      gl.deleteShader(sh);
      return null;
    }
    return sh;
  }

  private initProgram(gl: WebGL2RenderingContext): boolean {
    const vs = this.compileShader(gl, gl.VERTEX_SHADER, VERT_SRC);
    const fs = this.compileShader(gl, gl.FRAGMENT_SHADER, FRAG_SRC);
    if (!vs || !fs) return false;

    const prog = gl.createProgram();
    if (!prog) return false;
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      gl.deleteProgram(prog);
      return false;
    }

    const vao = gl.createVertexArray();
    const vbo = gl.createBuffer();
    if (!vao || !vbo) return false;

    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(
      gl.ARRAY_BUFFER,
      new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]),
      gl.STATIC_DRAW,
    );
    const loc = gl.getAttribLocation(prog, 'aPos');
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    gl.bindVertexArray(null);

    const tex = gl.createTexture();
    if (!tex) return false;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    this.program = prog;
    this.vao = vao;
    this.texture = tex;
    const names = [
      'uScene',
      'uRes',
      'uTime',
      'uRadioIntensity',
      'uGlitch',
      'uBloomStrength',
      'uGradeTint',
      'uWaterRect',
      'uVignette',
      'uGrain',
      'uFlashback',
    ];
    for (const n of names) {
      this.uniforms[n] = gl.getUniformLocation(prog, n);
    }
    return true;
  }

  public renderTo(
    worldCanvas: HTMLCanvasElement,
    outCtx: CanvasRenderingContext2D,
    params: PostFxParams,
  ): void {
    const gl = this.gl;
    if (gl && this.program && this.texture && this.vao) {
      gl.viewport(0, 0, this.width, this.height);
      gl.useProgram(this.program);
      gl.bindVertexArray(this.vao);

      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.texture);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, worldCanvas);

      gl.uniform1i(this.uniforms.uScene, 0);
      gl.uniform2f(this.uniforms.uRes, this.width, this.height);
      gl.uniform1f(this.uniforms.uTime, params.timeSec);
      gl.uniform1f(this.uniforms.uRadioIntensity, params.radioIntensity);
      gl.uniform1f(this.uniforms.uGlitch, params.glitch);
      gl.uniform1f(this.uniforms.uBloomStrength, params.bloomStrength);
      gl.uniform3f(
        this.uniforms.uGradeTint,
        params.gradeTint[0],
        params.gradeTint[1],
        params.gradeTint[2],
      );
      gl.uniform4f(
        this.uniforms.uWaterRect,
        params.waterRect[0],
        params.waterRect[1],
        params.waterRect[2],
        params.waterRect[3],
      );
      gl.uniform1f(this.uniforms.uVignette, params.vignette);
      gl.uniform1f(this.uniforms.uGrain, params.grain);
      gl.uniform1f(this.uniforms.uFlashback, params.flashback ?? 0);

      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      outCtx.drawImage(this.glCanvas, 0, 0, this.width, this.height);
      return;
    }

    // Graceful Canvas2D fallback if WebGL2 context unavailable
    outCtx.drawImage(worldCanvas, 0, 0, this.width, this.height);
    if (params.radioIntensity > 0.05) {
      outCtx.save();
      outCtx.fillStyle = `rgba(62, 198, 216, ${(params.radioIntensity * 0.1).toFixed(3)})`;
      outCtx.fillRect(0, 0, this.width, this.height);
      outCtx.restore();
    }
  }
}
