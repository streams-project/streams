import * as THREE from 'three';
import {
  loadCharacter3D,
  type Character3DInstance,
  type CharacterClipName,
} from './character_3d.js';
import type { SurfaceKind } from './world3d.js';

export type CharacterId = 'Maren' | 'Toby' | 'Theo' | 'Nadia' | 'Iris' | 'Callum';

export interface RigUpdateInput {
  dt: number;
  vx: number;
  facing: 1 | -1;
  lookTarget?: THREE.Vector3 | null;
  speaking: boolean;
  holdingRadio: boolean;
  jogging?: boolean;
  sitting?: boolean;
  interacting?: boolean;
  radioFreqNorm?: number;
  surface: SurfaceKind;
}

export interface RigUpdateResult {
  footstepTriggered: boolean;
  surface: SurfaceKind;
  headWorldPos: THREE.Vector3;
  radioWorldPos: THREE.Vector3;
}

export interface DynamicLight3D {
  position: THREE.Vector3;
  color: THREE.Color | string | number;
  intensity: number;
  radius: number;
}

interface CharacterSpriteManifest {
  idle: string;
  walk1?: string;
  walk2?: string;
  radio?: string;
  talk?: string;
  heightScale: number;
  headYRatio: number;
  ghost?: boolean;
}

const SPRITE_ASPECT = 256 / 384; // 0.6667
const BASE_WORLD_HEIGHT = 2.15; // Tuned to 2.5D coastal architecture proportions
const BOOT_BOTTOM_PAD_UV = 14.5 / 384; // Exact transparent pad beneath painted boot soles

const SPRITE_MANIFESTS: Record<CharacterId, CharacterSpriteManifest> = {
  Maren: {
    idle: 'assets/sprites/maren_idle.webp',
    walk1: 'assets/sprites/maren_walk1.webp',
    walk2: 'assets/sprites/maren_walk2.webp',
    radio: 'assets/sprites/maren_radio.webp',
    heightScale: 1.0,
    headYRatio: 0.91,
  },
  Toby: {
    idle: 'assets/sprites/toby_idle.webp',
    walk1: 'assets/sprites/toby_walk1.webp',
    walk2: 'assets/sprites/toby_walk2.webp',
    talk: 'assets/sprites/toby_talk.webp',
    heightScale: 1.03,
    headYRatio: 0.91,
  },
  Theo: {
    idle: 'assets/sprites/theo_idle.webp',
    heightScale: 1.05,
    headYRatio: 0.90,
  },
  Nadia: {
    idle: 'assets/sprites/nadia_idle.webp',
    heightScale: 0.98,
    headYRatio: 0.89,
  },
  Iris: {
    idle: 'assets/sprites/iris_idle.webp',
    heightScale: 0.96,
    headYRatio: 0.89,
  },
  Callum: {
    idle: 'assets/sprites/callum_idle.webp',
    heightScale: 1.06,
    headYRatio: 0.91,
    ghost: true,
  },
};

const SPRITE_VERT_SHADER = /* glsl */ `
  uniform float uStridePhase;
  uniform float uSpeedNorm;
  uniform float uIdleTime;
  uniform float uSpeakPulse;
  uniform float uLean;
  uniform float uHasWalkSprites;
  uniform float uSitBlend;
  uniform float uInteractBlend;
  uniform float uFacing;
  uniform float uLookTilt;

  varying vec2 vUv;
  varying vec3 vWorldPos;
  varying vec2 vScreenUv;

  void main() {
    vUv = uv;
    vec3 pos = position;

    // Height-normalized mask from boot soles (0.04) up to hair crown (0.95)
    float hNorm = clamp((uv.y - 0.04) / 0.90, 0.0, 1.0);
    float upperBody = smoothstep(0.42, 0.85, hNorm);
    float headMask = smoothstep(0.72, 0.94, hNorm);
    float lowerBody = 1.0 - smoothstep(0.06, 0.44, hNorm);

    // Subtle idle breathing expansion around chest
    float breath = sin(uIdleTime * 2.15) * 0.014;
    float torsoMask = smoothstep(0.35, 0.58, hNorm) * (1.0 - smoothstep(0.68, 0.88, hNorm));
    pos.x *= 1.0 + breath * torsoMask;
    pos.y += breath * 0.35 * upperBody;

    // Soft coastal wind sway on hair & coat hem
    float wind = sin(uIdleTime * 2.7 + hNorm * 4.8) * 0.016 * upperBody;
    pos.x += wind;

    // Velocity-proportional forward lean & speech cadence bob
    pos.x += uFacing * hNorm * uLean * 0.14;
    pos.y += uSpeakPulse * upperBody * 0.022;
    pos.x += uLookTilt * headMask * 0.032;

    // Interact crouch reach & sit blend
    pos.y -= uInteractBlend * upperBody * 0.09;
    pos.x += uFacing * uInteractBlend * upperBody * 0.08;
    pos.y -= uSitBlend * smoothstep(0.15, 0.75, hNorm) * 0.36;

    // Procedural smooth 60fps leg swing for single-sprite NPCs when walking
    if (uHasWalkSprites < 0.5 && uSpeedNorm > 0.02) {
      float sideBias = uv.x < 0.5 ? 1.0 : -1.0;
      float swing = sin(uStridePhase) * sideBias * lowerBody * uSpeedNorm;
      pos.x += swing * 0.16;
      pos.y += abs(cos(uStridePhase)) * lowerBody * uSpeedNorm * 0.04;
    }

    vec4 worldPosition = modelMatrix * vec4(pos, 1.0);
    vWorldPos = worldPosition.xyz;
    vScreenUv = uv;
    gl_Position = projectionMatrix * viewMatrix * worldPosition;
  }
`;

const SPRITE_FRAG_SHADER = /* glsl */ `
  uniform sampler2D uTexA;
  uniform sampler2D uTexB;
  uniform float uBlend;
  uniform float uFacing;
  uniform float uFacingSmooth;
  uniform vec2 uTexelSize;

  uniform vec3 uAmbientColor;
  uniform float uAmbientIntensity;
  uniform vec3 uLightPos[4];
  uniform vec3 uLightColor[4];
  uniform float uLightRadius[4];

  uniform float uGhost;
  uniform float uRadioGlow;
  uniform float uRadioLocked;
  uniform float uIdleTime;

  varying vec2 vUv;
  varying vec3 vWorldPos;
  varying vec2 vScreenUv;

  vec4 sampleCrossfade(vec2 sampleUv) {
    vec4 colA = texture2D(uTexA, sampleUv);
    vec4 colB = texture2D(uTexB, sampleUv);
    float aMix = mix(colA.a, colB.a, uBlend);
    vec3 rgbPremix = mix(colA.rgb * colA.a, colB.rgb * colB.a, uBlend);
    vec3 rgb = rgbPremix / max(aMix, 0.001);
    return vec4(rgb, aMix);
  }

  float sampleAlphaOnly(vec2 sampleUv) {
    float aA = texture2D(uTexA, clamp(sampleUv, 0.002, 0.998)).a;
    float aB = texture2D(uTexB, clamp(sampleUv, 0.002, 0.998)).a;
    return mix(aA, aB, uBlend);
  }

  void main() {
    // Flip horizontal UV cleanly for left-facing turns (uFacing < 0)
    vec2 uv = vec2(uFacing < 0.0 ? 1.0 - vUv.x : vUv.x, vUv.y);
    vec4 tex = sampleCrossfade(uv);
    if (tex.a < 0.03) discard;

    // Soft cylindrical normal across painted sprite silhouette
    float horiz = (vUv.x - 0.5) * 1.15;
    vec3 N = normalize(vec3(horiz, 0.14, 1.0));

    // Twilight ambient base so sprite integrates cleanly into painted night scenes
    vec3 ambientTerm = max(uAmbientColor * uAmbientIntensity, vec3(0.42, 0.48, 0.54));
    vec3 lightAccum = vec3(0.0);
    vec3 rimAccum = vec3(0.0);

    for (int i = 0; i < 4; i++) {
      float rad = uLightRadius[i];
      if (rad <= 0.01) continue;
      vec3 toLight = uLightPos[i] - vWorldPos;
      float dist = length(toLight);
      float att = pow(clamp(1.0 - dist / rad, 0.0, 1.0), 1.55);
      if (att <= 0.001) continue;

      vec3 L = toLight / max(dist, 0.001);
      float ndl = clamp(dot(N, L) * 0.62 + 0.38, 0.15, 1.0);
      lightAccum += uLightColor[i] * att * ndl * 0.92;

      // Crisp alpha-edge environmental rim lighting facing light source
      float dirSignX = uFacing < 0.0 ? -sign(L.x) : sign(L.x);
      vec2 edgeStep = vec2(dirSignX * 2.2 * uTexelSize.x, sign(L.y) * 1.4 * uTexelSize.y);
      float innerAlpha = sampleAlphaOnly(uv + edgeStep);
      float edgeMask = clamp((tex.a - innerAlpha) * 2.4, 0.0, 1.0);
      // Secondary silhouette boost on light-facing side
      float sideBias = smoothstep(-0.15, 0.42, (vUv.x - 0.5) * sign(L.x));
      rimAccum += uLightColor[i] * att * (edgeMask * 0.85 + sideBias * 0.12);
    }

    // Subtle boot contact darkening right near floor
    float footAo = mix(0.76, 1.0, smoothstep(0.035, 0.16, vUv.y));
    vec3 lit = tex.rgb * (ambientTerm + lightAccum) * footAo + rimAccum;

    // Physical radio screen glow around Maren's outstretched right hand
    if (uRadioGlow > 0.02) {
      vec2 handAnchor = vec2(uFacing < 0.0 ? 0.31 : 0.69, 0.54);
      float dHand = length((vUv - handAnchor) * vec2(1.0, 1.5));
      float glowMask = exp(-dHand * 14.0) * uRadioGlow;
      vec3 radioCol = mix(vec3(0.24, 0.95, 0.82), vec3(1.0, 0.40, 0.24), uRadioLocked);
      lit += radioCol * glowMask * (0.72 + 0.22 * sin(uIdleTime * 6.0));
    }

    float outAlpha = tex.a;
    // Callum translucent luminous amber-cyan memory treatment
    if (uGhost > 0.5) {
      float inner = sampleAlphaOnly(uv + vec2(2.5 * uTexelSize.x, 0.0));
      float innerL = sampleAlphaOnly(uv - vec2(2.5 * uTexelSize.x, 0.0));
      float rim = clamp((tex.a - min(inner, innerL)) * 2.8, 0.0, 1.0);
      float shimmer = 0.85 + 0.15 * sin(uIdleTime * 3.2 + vUv.y * 8.0);
      lit = mix(lit, vec3(0.58, 0.88, 0.98) * shimmer, 0.34);
      lit += vec3(0.96, 0.82, 0.48) * rim * 0.72;
      outAlpha *= 0.70;
    }

    // Clamp peak highlight gently so bloom stays cinematic
    lit = min(lit, vec3(1.65));

    gl_FragColor = vec4(lit, outAlpha);
    #include <colorspace_fragment>
  }
`;

function damp(current: number, target: number, lambda: number, dt: number): number {
  return THREE.MathUtils.lerp(current, target, 1 - Math.exp(-lambda * dt));
}

function createPlaceholderTexture(): THREE.DataTexture {
  const data = new Uint8Array([0, 0, 0, 0]);
  const tex = new THREE.DataTexture(data, 1, 1, THREE.RGBAFormat);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}

function createContactShadowTexture(): THREE.CanvasTexture {
  const c = document.createElement('canvas');
  c.width = 64;
  c.height = 64;
  const ctx = c.getContext('2d')!;
  const grad = ctx.createRadialGradient(32, 32, 3, 32, 32, 30);
  grad.addColorStop(0, 'rgba(6, 10, 16, 0.62)');
  grad.addColorStop(0.55, 'rgba(6, 10, 16, 0.28)');
  grad.addColorStop(1, 'rgba(6, 10, 16, 0)');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, 64, 64);
  const tex = new THREE.CanvasTexture(c);
  tex.needsUpdate = true;
  return tex;
}

function toColor(val: THREE.Color | string | number): THREE.Color {
  return val instanceof THREE.Color ? val.clone() : new THREE.Color(val);
}

/**
 * Smooth 60fps GPU Vertex-Animated & Dynamically Relit 2.5D Illustrated Character Rig.
 * Preserves full compatibility with `Breakwater3DGame` (`root`, `setWorldPos`, `setHighlighted`,
 * `update`, `dispose`) while upgrading visuals to hand-painted gouache sprites + real-time 3D relighting.
 */
export class CharacterRig {
  public readonly id: CharacterId;
  public readonly root = new THREE.Group();
  public onFootstep?: (surface: SurfaceKind) => void;

  private readonly manifest: CharacterSpriteManifest;
  private readonly spriteMesh: THREE.Mesh;
  private readonly shadowMesh: THREE.Mesh;
  private readonly selectRing: THREE.Mesh;
  private readonly radioLight: THREE.PointLight;
  private readonly shaderMat: THREE.ShaderMaterial;

  private readonly placeholderTex: THREE.DataTexture;
  private texIdle: THREE.Texture;
  private texWalk1: THREE.Texture | null = null;
  private texWalk2: THREE.Texture | null = null;
  private texRadio: THREE.Texture | null = null;
  private texTalk: THREE.Texture | null = null;

  private readonly geometries: THREE.BufferGeometry[] = [];
  private readonly materials: THREE.Material[] = [];
  private readonly textures: THREE.Texture[] = [];

  private model3d: Character3DInstance | null = null;
  private disposed = false;
  private turn3DYaw = Math.PI * 0.44;
  private look3DYaw = 0;
  private look3DPitch = 0;
  private readonly radio3DGroup = new THREE.Group();
  private readonly radio3DScreenMat: THREE.MeshBasicMaterial;
  private lastDynLights: DynamicLight3D[] = [];
  private lastAmbientColor = new THREE.Color(0x506a7c);
  private lastAmbientIntensity = 0.92;

  private visualScale = 1.0;
  private stridePhase = 0;
  private prevStepSin = 0;
  private idleTime = Math.random() * 10;
  private smoothSpeed = 0;
  private facingSign: -1 | 1 = 1;
  private smoothTurn = 1;
  private lookTilt = 0;
  private radioLift = 0;
  private sitBlend = 0;
  private interactBlend = 0;

  private readonly uniforms: {
    uTexA: { value: THREE.Texture };
    uTexB: { value: THREE.Texture };
    uBlend: { value: number };
    uFacing: { value: number };
    uFacingSmooth: { value: number };
    uTexelSize: { value: THREE.Vector2 };
    uStridePhase: { value: number };
    uSpeedNorm: { value: number };
    uIdleTime: { value: number };
    uSpeakPulse: { value: number };
    uLean: { value: number };
    uHasWalkSprites: { value: number };
    uSitBlend: { value: number };
    uInteractBlend: { value: number };
    uLookTilt: { value: number };
    uAmbientColor: { value: THREE.Color };
    uAmbientIntensity: { value: number };
    uLightPos: { value: THREE.Vector3[] };
    uLightColor: { value: THREE.Color[] };
    uLightRadius: { value: number[] };
    uGhost: { value: number };
    uRadioGlow: { value: number };
    uRadioLocked: { value: number };
  };

  constructor(id: CharacterId) {
    this.id = id;
    this.manifest = SPRITE_MANIFESTS[id];

    this.placeholderTex = createPlaceholderTexture();
    this.textures.push(this.placeholderTex);

    const loader = new THREE.TextureLoader();
    const loadSprite = (url: string, onReady: (tex: THREE.Texture) => void): void => {
      loader.load(url, (tex) => {
        tex.colorSpace = THREE.SRGBColorSpace;
        tex.minFilter = THREE.LinearMipmapLinearFilter;
        tex.magFilter = THREE.LinearFilter;
        tex.wrapS = THREE.ClampToEdgeWrapping;
        tex.wrapT = THREE.ClampToEdgeWrapping;
        tex.needsUpdate = true;
        this.textures.push(tex);
        onReady(tex);
      });
    };

    this.texIdle = this.placeholderTex;
    loadSprite(this.manifest.idle, (t) => {
      this.texIdle = t;
    });
    if (this.manifest.walk1) {
      this.texWalk1 = this.placeholderTex;
      loadSprite(this.manifest.walk1, (t) => {
        this.texWalk1 = t;
      });
    }
    if (this.manifest.walk2) {
      this.texWalk2 = this.placeholderTex;
      loadSprite(this.manifest.walk2, (t) => {
        this.texWalk2 = t;
      });
    }
    if (this.manifest.radio) {
      this.texRadio = this.placeholderTex;
      loadSprite(this.manifest.radio, (t) => {
        this.texRadio = t;
      });
    }
    if (this.manifest.talk) {
      this.texTalk = this.placeholderTex;
      loadSprite(this.manifest.talk, (t) => {
        this.texTalk = t;
      });
    }

    this.uniforms = {
      uTexA: { value: this.texIdle },
      uTexB: { value: this.texIdle },
      uBlend: { value: 0 },
      uFacing: { value: 1 },
      uFacingSmooth: { value: 1 },
      uTexelSize: { value: new THREE.Vector2(1 / 256, 1 / 384) },
      uStridePhase: { value: 0 },
      uSpeedNorm: { value: 0 },
      uIdleTime: { value: this.idleTime },
      uSpeakPulse: { value: 0 },
      uLean: { value: 0 },
      uHasWalkSprites: { value: this.texWalk1 && this.texWalk2 ? 1.0 : 0.0 },
      uSitBlend: { value: 0 },
      uInteractBlend: { value: 0 },
      uLookTilt: { value: 0 },
      uAmbientColor: { value: new THREE.Color(0x506a7c) },
      uAmbientIntensity: { value: 0.92 },
      uLightPos: {
        value: [
          new THREE.Vector3(),
          new THREE.Vector3(),
          new THREE.Vector3(),
          new THREE.Vector3(),
        ],
      },
      uLightColor: {
        value: [
          new THREE.Color(0x000000),
          new THREE.Color(0x000000),
          new THREE.Color(0x000000),
          new THREE.Color(0x000000),
        ],
      },
      uLightRadius: { value: [0, 0, 0, 0] },
      uGhost: { value: this.manifest.ghost ? 1.0 : 0.0 },
      uRadioGlow: { value: 0 },
      uRadioLocked: { value: 0 },
    };

    const h = BASE_WORLD_HEIGHT * this.manifest.heightScale;
    const w = h * SPRITE_ASPECT;
    const spriteGeo = new THREE.PlaneGeometry(w, h, 20, 40);
    // Shift geometry up so exact boot sole (`uv.y = 14.5 / 384`) rests cleanly on `y = 0`
    spriteGeo.translate(0, h * (0.5 - BOOT_BOTTOM_PAD_UV), 0);
    this.geometries.push(spriteGeo);

    this.shaderMat = new THREE.ShaderMaterial({
      uniforms: this.uniforms,
      vertexShader: SPRITE_VERT_SHADER,
      fragmentShader: SPRITE_FRAG_SHADER,
      transparent: true,
      depthWrite: false,
      alphaTest: 0.02,
      side: THREE.DoubleSide,
    });
    this.materials.push(this.shaderMat);

    this.spriteMesh = new THREE.Mesh(spriteGeo, this.shaderMat);
    this.spriteMesh.castShadow = false;
    this.spriteMesh.receiveShadow = false;
    this.root.add(this.spriteMesh);

    // Grounded soft elliptical contact shadow right beneath boot soles
    const shadowTex = createContactShadowTexture();
    this.textures.push(shadowTex);
    const shadowGeo = new THREE.PlaneGeometry(0.95, 0.36);
    shadowGeo.rotateX(-Math.PI / 2);
    const shadowMat = new THREE.MeshBasicMaterial({
      map: shadowTex,
      transparent: true,
      depthWrite: false,
      opacity: this.manifest.ghost ? 0.3 : 0.84,
    });
    this.geometries.push(shadowGeo);
    this.materials.push(shadowMat);
    this.shadowMesh = new THREE.Mesh(shadowGeo, shadowMat);
    this.shadowMesh.position.y = 0.012;
    this.root.add(this.shadowMesh);

    // Subtle ground highlight ring when hovered/focused as interactable
    const ringGeo = new THREE.RingGeometry(0.38, 0.46, 28);
    ringGeo.rotateX(-Math.PI / 2);
    const ringMat = new THREE.MeshBasicMaterial({
      color: 0x38f2c8,
      transparent: true,
      opacity: 0,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    this.geometries.push(ringGeo);
    this.materials.push(ringMat);
    this.selectRing = new THREE.Mesh(ringGeo, ringMat);
    this.selectRing.position.y = 0.018;
    this.root.add(this.selectRing);

    // Dynamic PointLight emitted from Maren's pocket radio onto surrounding diorama
    this.radioLight = new THREE.PointLight(0x38f2c8, 0, 3.2, 2);
    this.radioLight.position.set(0.35, h * 0.56, 0.35);
    this.root.add(this.radioLight);

    // Compact 3D Pocket Radio mesh for rigged `.glb` characters (`rightHandBone`)
    const rBodyGeo = new THREE.BoxGeometry(0.085, 0.135, 0.045);
    const rBodyMat = new THREE.MeshToonMaterial({ color: 0x202830 });
    const rScreenGeo = new THREE.PlaneGeometry(0.062, 0.036);
    this.radio3DScreenMat = new THREE.MeshBasicMaterial({ color: 0x38f2c8 });
    const rAntGeo = new THREE.CylinderGeometry(0.004, 0.007, 0.22, 6);
    const rAntMat = new THREE.MeshBasicMaterial({ color: 0x9aa8b0 });
    this.geometries.push(rBodyGeo, rScreenGeo, rAntGeo);
    this.materials.push(rBodyMat, this.radio3DScreenMat, rAntMat);

    const rBody = new THREE.Mesh(rBodyGeo, rBodyMat);
    const rScreen = new THREE.Mesh(rScreenGeo, this.radio3DScreenMat);
    rScreen.position.set(0, 0.028, 0.024);
    const rAnt = new THREE.Mesh(rAntGeo, rAntMat);
    rAnt.position.set(0.026, 0.16, 0);
    this.radio3DGroup.add(rBody, rScreen, rAnt);
    this.radio3DGroup.visible = false;
    this.root.add(this.radio3DGroup);

    // Asynchronously upgrade to real rigged `.glb` 3D character if staged in `assets/models/`
    void loadCharacter3D(id, BASE_WORLD_HEIGHT * this.manifest.heightScale).then((inst) => {
      if (!inst || this.disposed) {
        inst?.dispose();
        return;
      }
      this.model3d = inst;
      inst.root.rotation.y = this.turn3DYaw;
      this.root.add(inst.root);
      this.spriteMesh.visible = false;
      if (inst.rightHandBone) {
        inst.root.updateMatrixWorld(true);
        const ws = new THREE.Vector3();
        inst.rightHandBone.getWorldScale(ws);
        const inv = ws.y > 0.001 ? 1 / ws.y : 1;
        this.radio3DGroup.scale.setScalar(inv);
        this.radio3DGroup.position.set(0, 0, 0);
        inst.rightHandBone.add(this.radio3DGroup);
      } else {
        this.radio3DGroup.position.set(0.28, h * 0.56, 0.24);
        inst.root.add(this.radio3DGroup);
      }
    });
  }

  public isUsing3DModel(): boolean {
    return this.model3d !== null;
  }

  public setWorldPos(x: number, y: number, z: number): void {
    this.root.position.set(x, y, z);
  }

  public setVisualScale(scale: number): void {
    this.visualScale = Math.max(0.25, Math.min(3.0, scale));
    this.root.scale.setScalar(this.visualScale);
  }

  public setDynamicLights(
    lights: DynamicLight3D[],
    ambientColor?: THREE.Color | string | number,
    ambientIntensity?: number,
  ): void {
    this.lastDynLights = lights;
    if (ambientColor !== undefined) {
      const c = toColor(ambientColor);
      this.lastAmbientColor.copy(c);
      this.uniforms.uAmbientColor.value.copy(c);
    }
    if (ambientIntensity !== undefined) {
      this.lastAmbientIntensity = ambientIntensity;
      this.uniforms.uAmbientIntensity.value = ambientIntensity;
    }
    for (let i = 0; i < 4; i++) {
      const src = lights[i];
      if (src) {
        this.uniforms.uLightPos.value[i].copy(src.position);
        this.uniforms.uLightColor.value[i].copy(toColor(src.color)).multiplyScalar(src.intensity);
        this.uniforms.uLightRadius.value[i] = src.radius;
      } else {
        this.uniforms.uLightRadius.value[i] = 0;
      }
    }
    if (this.model3d) {
      this.model3d.updateLighting(
        this.lastDynLights,
        this.lastAmbientColor,
        this.lastAmbientIntensity,
      );
    }
  }

  public setHighlighted(on: boolean): void {
    const mat = this.selectRing.material as THREE.MeshBasicMaterial;
    mat.opacity = on ? 0.68 : 0;
  }

  public getHeadWorldPos(target = new THREE.Vector3()): THREE.Vector3 {
    this.root.updateMatrixWorld(true);
    if (this.model3d?.headBone) {
      this.model3d.headBone.getWorldPosition(target);
      target.y += 0.3 * this.visualScale;
      return target;
    }
    const h = BASE_WORLD_HEIGHT * this.manifest.heightScale * this.visualScale;
    target.set(0, h * this.manifest.headYRatio, 0);
    return target.applyMatrix4(this.root.matrixWorld);
  }

  public update(input: RigUpdateInput): RigUpdateResult {
    const dt = Math.max(1 / 240, Math.min(0.1, input.dt));
    this.idleTime += dt;

    const absVx = Math.abs(input.vx);
    this.smoothSpeed = damp(this.smoothSpeed, absVx, 12, dt);
    const speedNorm = Math.min(1.35, this.smoothSpeed / 3.8);

    // Smooth turn easing with gentle visual squeeze through center flip
    this.facingSign = input.facing;
    this.smoothTurn = damp(this.smoothTurn, input.facing, 15, dt);
    const absTurn = Math.max(0.28, Math.abs(this.smoothTurn));
    this.spriteMesh.scale.x = absTurn;

    this.sitBlend = damp(this.sitBlend, input.sitting ? 1 : 0, 7, dt);
    this.interactBlend = damp(this.interactBlend, input.interacting ? 1 : 0, 12, dt);
    this.radioLift = damp(this.radioLift, input.holdingRadio ? 1 : 0, 10, dt);

    // Real 60fps walk stride & exact heel-strike footstep trigger
    let footstepTriggered = false;
    if (speedNorm > 0.06 && this.sitBlend < 0.3) {
      this.stridePhase += dt * (5.2 + speedNorm * 4.4);
      const stepSin = Math.sin(this.stridePhase);
      if ((this.prevStepSin <= 0 && stepSin > 0) || (this.prevStepSin >= 0 && stepSin < 0)) {
        footstepTriggered = true;
        if (this.onFootstep) {
          this.onFootstep(input.surface);
        }
      }
      this.prevStepSin = stepSin;
    } else {
      this.stridePhase +=
        (Math.round(this.stridePhase / Math.PI) * Math.PI - this.stridePhase) * Math.min(1, dt * 8);
      this.prevStepSin = Math.sin(this.stridePhase);
    }

    // 4-beat cross-blended sprite selection when actively walking; crisp single sprite when idle
    let texA: THREE.Texture = this.texIdle;
    let texB: THREE.Texture = this.texIdle;
    let blend = 0;

    if (this.texRadio && this.radioLift > 0.15 && speedNorm < 0.08) {
      if (this.radioLift >= 0.88) {
        texA = this.texRadio;
        texB = this.texRadio;
        blend = 0;
      } else {
        texA = this.texIdle;
        texB = this.texRadio;
        blend = THREE.MathUtils.smoothstep(this.radioLift, 0.15, 0.88);
      }
    } else if (this.texWalk1 && this.texWalk2 && speedNorm >= 0.08 && this.sitBlend < 0.3) {
      const twoPi = Math.PI * 2;
      const p = ((this.stridePhase % twoPi) + twoPi) % twoPi;
      const q = Math.PI * 0.5;
      if (p < q) {
        texA = this.texIdle;
        texB = this.texWalk1;
        blend = THREE.MathUtils.smoothstep(p / q, 0, 1);
      } else if (p < q * 2) {
        texA = this.texWalk1;
        texB = this.texIdle;
        blend = THREE.MathUtils.smoothstep((p - q) / q, 0, 1);
      } else if (p < q * 3) {
        texA = this.texIdle;
        texB = this.texWalk2;
        blend = THREE.MathUtils.smoothstep((p - q * 2) / q, 0, 1);
      } else {
        texA = this.texWalk2;
        texB = this.texIdle;
        blend = THREE.MathUtils.smoothstep((p - q * 3) / q, 0, 1);
      }
      if (this.texRadio && this.radioLift > 0.4) {
        texB = this.texRadio;
        blend = Math.max(blend, this.radioLift * 0.72);
      }
    } else if (this.texTalk && input.speaking) {
      // Crisp talk pose without sustained 50/50 arm ghosting
      texA = this.texTalk;
      texB = this.texTalk;
      blend = 0;
    } else {
      // Settled idle: lock sharply onto idleTex with zero leftover walk/talk blend
      texA = this.texIdle;
      texB = this.texIdle;
      blend = 0;
      if (speedNorm < 0.08) {
        this.smoothSpeed = Math.min(this.smoothSpeed, 0.15);
      }
    }

    // Continuous 60fps vertical stride bounce & shadow compression
    const walkBob = Math.abs(Math.sin(this.stridePhase)) * 0.042 * Math.min(1, speedNorm);
    this.spriteMesh.position.y = walkBob;
    this.shadowMesh.scale.set(1.0 - walkBob * 1.6, 1, 1.0 - walkBob * 1.2);

    // Subtle head look tilt toward lookTarget
    let targetTilt = 0;
    if (input.lookTarget) {
      const dx = input.lookTarget.x - this.root.position.x;
      targetTilt = THREE.MathUtils.clamp(dx * 0.14, -0.65, 0.65);
    }
    this.lookTilt = damp(this.lookTilt, targetTilt, 8, dt);

    // Radio hand light glow
    const fNorm = input.radioFreqNorm ?? 0.3;
    const lockedTone = fNorm > 0.72;
    this.radioLight.intensity = this.radioLift * 1.35;
    this.radioLight.color.setHex(lockedTone ? 0xff5a36 : 0x38f2c8);
    this.radioLight.position.x = this.facingSign * 0.38;

    if (this.model3d) {
      // Smooth 3D character turn (`+Math.PI*0.44` right <-> `-Math.PI*0.44` left)
      const desiredYaw = input.facing > 0 ? Math.PI * 0.44 : -Math.PI * 0.44;
      this.turn3DYaw = damp(this.turn3DYaw, desiredYaw, 10, dt);
      this.model3d.root.rotation.y = this.turn3DYaw;

      let clip: CharacterClipName = 'idle';
      let ts = 1.0;
      if (input.jogging && speedNorm >= 0.08) {
        clip = 'jog';
        ts = THREE.MathUtils.clamp(speedNorm * 0.95, 0.85, 1.3);
      } else if (speedNorm >= 0.08) {
        clip = 'walk';
        ts = THREE.MathUtils.clamp(speedNorm * 1.05, 0.72, 1.25);
      } else if (input.holdingRadio) {
        clip = 'radio';
      } else if (input.speaking) {
        clip = 'talk';
      }
      this.model3d.playClip(clip, ts);
      this.model3d.mixer.update(dt);
      this.model3d.updateLighting(
        this.lastDynLights,
        this.lastAmbientColor,
        this.lastAmbientIntensity,
      );

      // Head-bone look-at toward active speaker / interactable
      if (this.model3d.headBone) {
        let tgtYaw = 0;
        let tgtPitch = 0;
        if (input.lookTarget) {
          const headPos = new THREE.Vector3();
          this.model3d.headBone.getWorldPosition(headPos);
          const dx = input.lookTarget.x - headPos.x;
          const dy = input.lookTarget.y - headPos.y;
          const dz = input.lookTarget.z - headPos.z;
          let relYaw = Math.atan2(dx, dz) - this.turn3DYaw;
          while (relYaw > Math.PI) relYaw -= Math.PI * 2;
          while (relYaw < -Math.PI) relYaw += Math.PI * 2;
          tgtYaw = THREE.MathUtils.clamp(relYaw, -0.55, 0.55);
          tgtPitch = THREE.MathUtils.clamp(-Math.atan2(dy, Math.hypot(dx, dz)), -0.28, 0.28);
        }
        this.look3DYaw = damp(this.look3DYaw, tgtYaw, 8, dt);
        this.look3DPitch = damp(this.look3DPitch, tgtPitch, 8, dt);
        const speakNod = input.speaking ? Math.sin(this.idleTime * 6.5) * 0.075 : 0;
        this.model3d.headBone.rotation.y = this.look3DYaw;
        this.model3d.headBone.rotation.x = this.look3DPitch + speakNod;
      }

      this.radio3DGroup.visible = this.radioLift > 0.2;
      this.radio3DScreenMat.color.setHex(lockedTone ? 0xff5a36 : 0x38f2c8);
    }

    // Push 2.5D fallback shader uniforms
    this.uniforms.uTexA.value = texA;
    this.uniforms.uTexB.value = texB;
    this.uniforms.uBlend.value = blend;
    this.uniforms.uFacing.value = this.facingSign;
    this.uniforms.uFacingSmooth.value = this.smoothTurn;
    this.uniforms.uStridePhase.value = this.stridePhase;
    this.uniforms.uSpeedNorm.value = speedNorm;
    this.uniforms.uIdleTime.value = this.idleTime;
    this.uniforms.uSpeakPulse.value = input.speaking ? Math.sin(this.idleTime * 9.0) : 0;
    this.uniforms.uLean.value = damp(this.uniforms.uLean.value, Math.min(1, speedNorm), 10, dt);
    this.uniforms.uSitBlend.value = this.sitBlend;
    this.uniforms.uInteractBlend.value = this.interactBlend;
    this.uniforms.uLookTilt.value = this.lookTilt;
    this.uniforms.uRadioGlow.value = this.radioLift;
    this.uniforms.uRadioLocked.value = lockedTone ? 1.0 : 0.0;

    const headWorldPos = this.getHeadWorldPos();
    if (!this.model3d) {
      headWorldPos.y += walkBob * this.visualScale;
    }

    const radioWorldPos = new THREE.Vector3();
    if (this.model3d && this.radio3DGroup.visible) {
      this.radio3DGroup.getWorldPosition(radioWorldPos);
    } else {
      this.radioLight.getWorldPosition(radioWorldPos);
    }

    return {
      footstepTriggered,
      surface: input.surface,
      headWorldPos,
      radioWorldPos,
    };
  }

  public dispose(): void {
    this.disposed = true;
    this.model3d?.dispose();
    for (const g of this.geometries) g.dispose();
    for (const m of this.materials) m.dispose();
    for (const t of this.textures) t.dispose();
  }
}
