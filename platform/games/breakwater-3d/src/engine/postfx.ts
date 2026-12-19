import * as THREE from 'three';
import { EffectComposer } from 'three/examples/jsm/postprocessing/EffectComposer.js';
import { OutputPass } from 'three/examples/jsm/postprocessing/OutputPass.js';
import { RenderPass } from 'three/examples/jsm/postprocessing/RenderPass.js';
import { ShaderPass } from 'three/examples/jsm/postprocessing/ShaderPass.js';
import { UnrealBloomPass } from 'three/examples/jsm/postprocessing/UnrealBloomPass.js';

export interface PostFx3DParams {
  timeSec: number;
  caStrength: number;
  vhsIntensity: number;
  flashbackMix: number;
  possessionMix: number;
  vignette: number;
}

const BreakwaterGradeShader = {
  uniforms: {
    tDiffuse: { value: null },
    uTime: { value: 0 },
    uCa: { value: 0.0014 },
    uVhs: { value: 0 },
    uFlashback: { value: 0 },
    uPossession: { value: 0 },
    uVignette: { value: 0.34 },
  },
  vertexShader: /* glsl */ `
    varying vec2 vUv;
    void main() {
      vUv = uv;
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }
  `,
  fragmentShader: /* glsl */ `
    uniform sampler2D tDiffuse;
    uniform float uTime;
    uniform float uCa;
    uniform float uVhs;
    uniform float uFlashback;
    uniform float uPossession;
    uniform float uVignette;
    varying vec2 vUv;

    float hash21(vec2 p) {
      p = fract(p * vec2(123.34, 456.21));
      p += dot(p, p + 45.32);
      return fract(p.x * p.y);
    }

    void main() {
      vec2 uv = vUv;

      // Rolling VHS head-switching tear + S-curve sync shear during time-loop / anomaly spikes
      float vhs = clamp(uVhs, 0.0, 0.72);
      if (vhs > 0.01) {
        float tearBand = smoothstep(0.04, 0.0, abs(fract(uv.y - uTime * 0.72) - 0.14));
        float shear = sin(uv.y * 46.0 + uTime * 26.0) * 0.008 * vhs;
        uv.x = clamp(uv.x + shear + tearBand * 0.024 * vhs, 0.0, 1.0);
      }

      float safeCa = clamp(uCa, 0.0, 0.25) * 0.032;
      vec2 offset = (uv - 0.5) * safeCa;
      float r = texture2D(tDiffuse, clamp(uv + offset, 0.0, 1.0)).r;
      float g = texture2D(tDiffuse, uv).g;
      float b = texture2D(tDiffuse, clamp(uv - offset, 0.0, 1.0)).b;
      vec3 col = vec3(r, g, b);

      // Rolling VHS snow static streaks
      if (vhs > 0.01) {
        float snow = hash21(vec2(floor(uv.x * 320.0), floor(uv.y * 180.0 + uTime * 60.0)));
        float scan = smoothstep(0.88, 1.0, sin(uv.y * 28.0 - uTime * 16.0));
        col += vec3(snow) * scan * 0.18 * vhs;
      }

      // Warm sunlit apricot/gold dreamy memory flashback grade
      if (uFlashback > 0.005) {
        float lum = dot(col, vec3(0.299, 0.587, 0.114));
        vec3 warmGold = vec3(1.18, 0.96, 0.68) * (col * 1.12 + vec3(0.11, 0.075, 0.028));
        vec3 edgeGlow = vec3(0.32, 0.21, 0.08) * smoothstep(0.25, 0.92, length(vUv - 0.5));
        col = mix(col, warmGold + edgeGlow + lum * vec3(0.08, 0.05, 0.01), uFlashback);
      }

      // Blood-crimson Breakwater Bunker possession tint
      if (uPossession > 0.005) {
        vec3 crimson = col * vec3(1.52, 0.32, 0.28);
        col = mix(col, crimson, uPossession);
      }

      // Subtle coastal teal-slate film grading & silky 35mm fine grain
      vec3 tealLift = vec3(0.014, 0.024, 0.028);
      col = pow(max(col + tealLift * (1.0 - col), 0.0), vec3(0.94)) * 1.07;
      float grain = (hash21(vUv * vec2(1280.0, 720.0) + fract(uTime) * 97.0) - 0.5) * 0.0085;
      col += grain;

      float dist = length(vUv - 0.5);
      float vig = smoothstep(0.42, 0.96, dist);
      col *= 1.0 - vig * clamp(uVignette, 0.0, 0.58);

      gl_FragColor = vec4(max(col, 0.0), 1.0);
    }
  `,
};

/**
 * Three.js WebGL2 Post-Processing Pipeline:
 * Real GPU UnrealBloom on lanterns/campfire/rift + custom film grain,
 * chromatic aberration, VHS head-switching tear, flashback gold, and possession crimson.
 */
export class PostFx3D {
  public readonly renderer: THREE.WebGLRenderer;
  public readonly composer: EffectComposer;
  public readonly backend: 'webgl2' | 'canvas2d' = 'webgl2';
  private bloomPass: UnrealBloomPass;
  private gradePass: ShaderPass;

  constructor(canvas: HTMLCanvasElement, scene: THREE.Scene, camera: THREE.Camera) {
    this.renderer = new THREE.WebGLRenderer({
      canvas,
      antialias: true,
      powerPreference: 'high-performance',
    });
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    this.renderer.setPixelRatio(dpr);
    this.renderer.setSize(1280, 720, false);
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.08;

    this.composer = new EffectComposer(this.renderer);
    this.composer.setSize(1280, 720);
    this.composer.setPixelRatio(dpr);

    const renderPass = new RenderPass(scene, camera);
    this.composer.addPass(renderPass);

    this.bloomPass = new UnrealBloomPass(new THREE.Vector2(1280, 720), 0.4, 0.54, 0.72);
    this.composer.addPass(this.bloomPass);

    this.gradePass = new ShaderPass(BreakwaterGradeShader);
    this.composer.addPass(this.gradePass);

    const outputPass = new OutputPass();
    this.composer.addPass(outputPass);
  }

  public resize(width = 1280, height = 720): void {
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    this.renderer.setPixelRatio(dpr);
    this.renderer.setSize(width, height, false);
    this.composer.setPixelRatio(dpr);
    this.composer.setSize(width, height);
    this.bloomPass.setSize(width, height);
  }

  public render(params: PostFx3DParams): void {
    this.gradePass.uniforms.uTime.value = params.timeSec;
    this.gradePass.uniforms.uCa.value = params.caStrength;
    this.gradePass.uniforms.uVhs.value = params.vhsIntensity;
    this.gradePass.uniforms.uFlashback.value = params.flashbackMix;
    this.gradePass.uniforms.uPossession.value = params.possessionMix;
    this.gradePass.uniforms.uVignette.value = params.vignette;
    this.bloomPass.strength = 0.4 + params.flashbackMix * 0.22 + Math.min(0.24, params.vhsIntensity * 0.16);
    this.composer.render();
  }

  public dispose(): void {
    this.composer.dispose();
    this.renderer.dispose();
  }
}
