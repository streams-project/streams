import * as THREE from 'three';
import {
  DIORAMA_HEIGHT,
  DIORAMA_WIDTH,
  DIORAMA_ZONES,
  sampleFloorPoint,
  uToWorldX,
  uvToWorld,
  worldXToU,
  type DioramaZoneId,
  type DioramaZoneSpec,
  type SurfaceKind,
} from './dioramas.js';
import type { DynamicLight3D } from './rig.js';
import { createRadialSpriteTexture } from './textures.js';

export type { DioramaZoneId, DioramaZoneSpec, SurfaceKind } from './dioramas.js';
export type ZoneId = DioramaZoneId;

export interface TerrainSample {
  x: number;
  y: number;
  z: number;
  slope: number;
  surface: SurfaceKind;
  zone: DioramaZoneId;
  camTargetY: number;
  camDist: number;
  fogDensity: number;
}

export interface Interactable3D {
  id: string;
  label: string;
  actionHint: string;
  worldPos: THREE.Vector3;
  badgePos: THREE.Vector3;
  radius: number;
  zone: DioramaZoneId;
  kind:
    | 'talk'
    | 'bonfire'
    | 'rock_skip'
    | 'signpost'
    | 'rift'
    | 'tape_reel'
    | 'door'
    | 'tower'
    | 'log';
  targetX: number;
}

const MAX_LIGHTS = 6;
const CHAR_Z = 0.72;

const DioramaVertexShader = /* glsl */ `
  uniform sampler2D uDepth;
  uniform float uDispScale;
  varying vec2 vImgUv;
  varying vec3 vWorldPos;

  void main() {
    // Core painting maps [-12..+12] x [-6.75..+6.75] cleanly to UV [0..1];
    // outer 10% overscan border clamps smoothly so parallax never exposes edges.
    vec2 imgUv = position.xy / vec2(${DIORAMA_WIDTH.toFixed(1)}, ${DIORAMA_HEIGHT.toFixed(1)}) + 0.5;
    vec2 cUv = clamp(imgUv, 0.0, 1.0);
    vImgUv = imgUv;

    float edgeFade = smoothstep(0.0, 0.04, min(min(cUv.x, 1.0 - cUv.x), min(cUv.y, 1.0 - cUv.y)));
    float d = texture2D(uDepth, cUv).r;
    float disp = (d - 0.45) * uDispScale * edgeFade;
    // Keep relief cleanly behind character boot corridor (CHAR_Z = 0.72)
    disp = min(disp, 0.52);

    vec3 displaced = position + vec3(0.0, 0.0, disp);
    vec4 wp = modelMatrix * vec4(displaced, 1.0);
    vWorldPos = wp.xyz;
    gl_Position = projectionMatrix * viewMatrix * wp;
  }
`;

const DioramaFragmentShader = /* glsl */ `
  uniform sampler2D uAlbedo;
  uniform sampler2D uNormal;
  uniform float uTime;
  uniform vec3 uAmbientColor;
  uniform float uAmbientIntensity;
  uniform vec3 uLightPos[${MAX_LIGHTS}];
  uniform vec3 uLightColor[${MAX_LIGHTS}];
  uniform float uLightRadius[${MAX_LIGHTS}];
  uniform vec4 uWaterRect;
  uniform vec3 uWaterTint;
  uniform float uWaterShimmer;
  uniform float uFlashback;
  uniform float uPossession;

  varying vec2 vImgUv;
  varying vec3 vWorldPos;

  void main() {
    vec2 cUv = clamp(vImgUv, 0.0, 1.0);
    float vTop = 1.0 - cUv.y;

    // Silky horizontal water shimmer striations inside zone waterRect (u0, v0, u1, v1)
    float wMask = 0.0;
    vec2 sampleUv = cUv;
    float shimmer = 0.0;
    if (uWaterRect.z > uWaterRect.x && uWaterRect.w > uWaterRect.y) {
      float mx = smoothstep(uWaterRect.x, uWaterRect.x + 0.06, cUv.x)
               * smoothstep(uWaterRect.z, uWaterRect.z - 0.06, cUv.x);
      float my = smoothstep(uWaterRect.y, uWaterRect.y + 0.06, vTop)
               * smoothstep(uWaterRect.w, uWaterRect.w - 0.06, vTop);
      wMask = mx * my;
      if (wMask > 0.005) {
        float waveA = sin(vTop * 165.0 + sin(cUv.x * 14.0 + uTime * 1.1) * 2.4 - uTime * 1.8);
        float waveB = sin(vTop * 95.0 - sin(cUv.x * 9.0 - uTime * 0.85) * 1.8 + uTime * 1.2);
        shimmer = smoothstep(0.45, 0.98, waveA * 0.55 + waveB * 0.45) * wMask;
        sampleUv += vec2((waveA * 0.55 + waveB * 0.45) * 0.0007, waveB * 0.0004) * wMask;
      }
    }

    vec3 albedo = texture2D(uAlbedo, clamp(sampleUv, 0.0, 1.0)).rgb;
    vec3 n = normalize(texture2D(uNormal, cUv).xyz * 2.0 - 1.0);

    // Base painterly lighting preserves original gouache values while adding real 3D normal relief
    vec3 accumLight = mix(vec3(0.84), uAmbientColor * (0.95 + uAmbientIntensity * 0.35), 0.38);

    for (int i = 0; i < ${MAX_LIGHTS}; i++) {
      float rad = uLightRadius[i];
      if (rad > 0.01) {
        vec3 toL = uLightPos[i] - vWorldPos;
        float dist = length(toL);
        if (dist < rad) {
          vec3 lDir = toL / max(0.001, dist);
          float atten = pow(1.0 - dist / rad, 1.6);
          float ndotl = max(0.18, dot(n, lDir));
          accumLight += uLightColor[i] * atten * ndotl * 0.72;
        }
      }
    }

    vec3 col = albedo * accumLight;

    // Subtle moonlight / anomaly horizontal shimmer over animated water
    if (wMask > 0.005) {
      col += uWaterTint * shimmer * uWaterShimmer * 0.14;
    }

    if (uFlashback > 0.01) {
      vec3 warm = col * vec3(1.22, 1.04, 0.78) + vec3(0.05, 0.032, 0.01);
      col = mix(col, warm, uFlashback * 0.72);
    }
    if (uPossession > 0.01) {
      vec3 crim = col * vec3(1.38, 0.44, 0.42);
      col = mix(col, crim, uPossession * 0.72);
    }

    gl_FragColor = vec4(col, 1.0);
  }
`;

const VolumetricBeamShader = {
  vertexShader: /* glsl */ `
    varying vec2 vUv;
    varying vec3 vNormalView;
    varying vec3 vViewPos;
    void main() {
      vUv = uv;
      vec4 mv = modelViewMatrix * vec4(position, 1.0);
      vViewPos = -mv.xyz;
      vNormalView = normalize(normalMatrix * normal);
      gl_Position = projectionMatrix * mv;
    }
  `,
  fragmentShader: /* glsl */ `
    uniform float uTime;
    uniform vec3 uColor;
    uniform float uOpacity;
    varying vec2 vUv;
    varying vec3 vNormalView;
    varying vec3 vViewPos;

    void main() {
      float tipFade = smoothstep(0.0, 0.14, vUv.y);
      float farFade = pow(clamp(1.0 - vUv.y, 0.0, 1.0), 1.9);
      float radial = pow(abs(dot(normalize(vNormalView), normalize(vViewPos))), 1.35);
      float shimmer = 0.85 + 0.15 * sin(vUv.y * 18.0 - uTime * 2.2 + vUv.x * 12.56);
      float alpha = tipFade * farFade * radial * shimmer * uOpacity;
      gl_FragColor = vec4(uColor, alpha);
    }
  `,
};

const CrimsonTearShader = {
  vertexShader: /* glsl */ `
    varying vec2 vUv;
    void main() {
      vUv = uv;
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }
  `,
  fragmentShader: /* glsl */ `
    uniform float uTime;
    varying vec2 vUv;

    void main() {
      vec2 p = vUv * 2.0 - 1.0;
      float bolt = sin(p.y * 18.0 + uTime * 19.0) * 0.075
                 + sin(p.y * 47.0 - uTime * 31.0) * 0.036
                 + cos(p.y * 93.0 + uTime * 44.0) * 0.018;
      float dist = abs(p.x - bolt);
      float taper = smoothstep(1.0, 0.15, abs(p.y));
      float core = exp(-dist * 34.0) * taper;
      float corona = exp(-dist * 8.5) * taper;
      vec3 col = vec3(1.0, 0.14, 0.22) * corona * 1.45 + vec3(1.0, 0.88, 0.82) * core * 2.2;
      float alpha = clamp((corona * 0.92 + core) * taper, 0.0, 1.0);
      gl_FragColor = vec4(col, alpha);
    }
  `,
};

const EmeraldRiftPlasmaShader = {
  vertexShader: /* glsl */ `
    varying vec2 vUv;
    void main() {
      vUv = uv;
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }
  `,
  fragmentShader: /* glsl */ `
    uniform float uTime;
    varying vec2 vUv;

    float sdEquilateralTriangle(vec2 p, float r) {
      const float k = 1.732050808;
      p.x = abs(p.x) - r;
      p.y = p.y + r / k;
      if (p.x + k * p.y > 0.0) p = vec2(p.x - k * p.y, -k * p.x - p.y) / 2.0;
      p.x -= clamp(p.x, -2.0 * r, 0.0);
      return -length(p) * sign(p.y);
    }

    void main() {
      vec2 p = (vUv * 2.0 - 1.0) * vec2(1.08, 1.08);
      p.y += 0.12;
      float d = sdEquilateralTriangle(p, 0.62);

      float ripple = 0.5 + 0.5 * sin(d * 38.0 - uTime * 8.5 + atan(p.y, p.x) * 3.0);
      float inside = smoothstep(0.02, -0.04, d);
      float edgeGlow = exp(-abs(d) * 26.0);
      float outerAura = exp(-max(0.0, d) * 7.5);

      vec3 emerald = vec3(0.06, 0.94, 0.54);
      vec3 mintRim = vec3(0.29, 1.0, 0.75);
      vec3 col = emerald * (inside * (0.18 + 0.56 * ripple) + outerAura * 0.52)
               + mintRim * edgeGlow * 0.92;
      float alpha = clamp(inside * (0.42 + 0.42 * ripple) + edgeGlow * 0.92 + outerAura * 0.36, 0.0, 1.0);
      gl_FragColor = vec4(col, alpha);
    }
  `,
};

const ViaductHazeShader = {
  vertexShader: /* glsl */ `
    varying vec2 vUv;
    void main() {
      vUv = uv;
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }
  `,
  fragmentShader: /* glsl */ `
    uniform float uTime;
    uniform float uLocked;
    varying vec2 vUv;

    void main() {
      vec2 p = vUv * 2.0 - 1.0;
      float r = length(p * vec2(1.1, 0.85));
      float feather = smoothstep(1.0, 0.15, r);
      float scan = pow(0.5 + 0.5 * sin(vUv.y * 85.0 - uTime * 13.0 + sin(vUv.x * 10.0) * 1.6), 3.0);
      float vertShift = 0.5 + 0.5 * sin(vUv.x * 22.0 + uTime * 3.8);
      vec3 c1 = mix(vec3(0.20, 0.88, 0.82), vec3(0.42, 1.0, 0.68), uLocked);
      vec3 c2 = mix(vec3(0.92, 0.42, 0.34), vec3(0.24, 0.96, 0.78), uLocked);
      vec3 col = mix(c1, c2, vertShift * 0.38);
      float alpha = feather * (0.06 + 0.18 * scan);
      gl_FragColor = vec4(col, alpha);
    }
  `,
};

const FeatheredFgShader = {
  vertexShader: /* glsl */ `
    varying vec2 vUv;
    void main() {
      vUv = uv;
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }
  `,
  fragmentShader: /* glsl */ `
    uniform sampler2D uMap;
    uniform vec3 uTint;
    uniform float uOpacity;
    varying vec2 vUv;

    void main() {
      vec4 tex = texture2D(uMap, vUv);
      float edgeMask = smoothstep(0.0, 0.28, vUv.x)
                     * smoothstep(1.0, 0.68, vUv.x)
                     * smoothstep(1.0, 0.58, vUv.y);
      float alpha = tex.a * edgeMask * uOpacity;
      if (alpha < 0.01) discard;
      gl_FragColor = vec4(tex.rgb * uTint, alpha);
    }
  `,
};

interface ZoneTexBundle {
  albedo: THREE.Texture;
  depth: THREE.Texture;
  normal: THREE.Texture;
  fg: THREE.Texture | null;
}

function makeFlatTexture(r: number, g: number, b: number, a: number, srgb: boolean): THREE.DataTexture {
  const tex = new THREE.DataTexture(new Uint8Array([r, g, b, a]), 1, 1, THREE.RGBAFormat);
  tex.colorSpace = srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  tex.wrapS = THREE.ClampToEdgeWrapping;
  tex.wrapT = THREE.ClampToEdgeWrapping;
  tex.needsUpdate = true;
  return tex;
}

function normalizeZoneId(id: string): DioramaZoneId {
  if (id === 'bonfire_beach') return 'ferry_cove';
  if (id === 'viaduct_bunker') return 'relay_viaduct';
  if (id in DIORAMA_ZONES) return id as DioramaZoneId;
  return 'ferry_cove';
}

export function sampleWorldTerrain(x: number, zoneId: DioramaZoneId = 'ferry_cove'): TerrainSample {
  const spec = DIORAMA_ZONES[zoneId];
  const u = worldXToU(x);
  const fp = sampleFloorPoint(spec, u);
  return {
    x: fp.x,
    y: fp.y,
    z: CHAR_Z,
    slope: fp.slope,
    surface: spec.surface,
    zone: spec.id,
    camTargetY: 0,
    camDist: 17.8,
    fogDensity: 0,
  };
}

/**
 * Depth-Displaced, Normal-Mapped Painted 3D Diorama Engine (`World3D`).
 * Renders all 5 gouache coastal zones with real-time normal-mapped point lighting,
 * GLSL water ripples, 3-stage Sea Caves rift, volumetric light shafts, and foreground silhouettes.
 */
export class World3D {
  public readonly scene = new THREE.Scene();
  public readonly walkableMeshes: THREE.Object3D[] = [];
  public readonly interactables: Interactable3D[] = [];

  private activeZoneId: DioramaZoneId = 'ferry_cove';
  private zoneBundles = new Map<DioramaZoneId, ZoneTexBundle>();
  private fallbackAlbedo = makeFlatTexture(18, 34, 42, 255, true);
  private fallbackDepth = makeFlatTexture(115, 115, 115, 255, false);
  private fallbackNormal = makeFlatTexture(128, 128, 255, 255, false);
  private spriteTex: THREE.Texture;

  private dioramaMat: THREE.ShaderMaterial;
  private dioramaMesh: THREE.Mesh;
  private fgMesh: THREE.Mesh;
  private fgMat: THREE.ShaderMaterial;
  private rayPlane = new THREE.Plane(new THREE.Vector3(0, 0, 1), -CHAR_Z);

  // Bespoke Zone Atmospheric Overlays
  private ferryGroup = new THREE.Group();
  private lighthousePivot = new THREE.Group();
  private lighthouseHalo: THREE.Sprite;
  private bonfireEmbers: THREE.Points;
  private bonfireGlow: THREE.Sprite;
  private emberSeeds: Array<{ speed: number; phase: number; radius: number }> = [];
  private skipStone: THREE.Mesh;
  private skipRipples: THREE.Mesh[] = [];
  private skipTimer = -1;

  private pineGroup = new THREE.Group();
  private pineFireflies: THREE.Points;
  private pineSeeds: Array<{ bx: number; by: number; phase: number }> = [];

  private cavesGroup = new THREE.Group();
  private riftGroup = new THREE.Group();
  private riftYellowTri: THREE.LineLoop;
  private riftYellowHalo: THREE.Sprite;
  private riftCrimsonCrack: THREE.Mesh;
  private riftCrimsonMat: THREE.ShaderMaterial;
  private riftEmeraldPlane: THREE.Mesh;
  private riftEmeraldMat: THREE.ShaderMaterial;
  private riftCornerTris: THREE.LineLoop[] = [];
  private riftSparks: THREE.Points;
  private riftSparkSeeds: Array<{ speed: number; phase: number; rx: number }> = [];

  private viaductGroup = new THREE.Group();
  private loopHazeMesh: THREE.Mesh;
  private loopHazeMat: THREE.ShaderMaterial;
  private lampHalos: Array<{ sprite: THREE.Sprite; phase: number }> = [];
  private beaconHalo: THREE.Sprite;
  private doorGlowHalo: THREE.Sprite;

  private bunkerGroup = new THREE.Group();
  private tubeHalo: THREE.Sprite;

  // Dynamic Runtime State
  private riftStage: 0 | 1 | 2 | 3 | 4 = 1;
  private bonfireLit = true;
  private loopActive = true;
  private flashbackMix = 0;
  private possessionMix = 0;
  private radioGlowActive = false;
  private radioGlowPos = new THREE.Vector3();
  private radioGlowColor = new THREE.Color(0x38f2c8);
  private liveLights: DynamicLight3D[] = [];
  private disposables: Array<{ dispose: () => void }> = [];

  constructor() {
    this.scene.background = new THREE.Color(0x09161d);
    this.spriteTex = createRadialSpriteTexture();
    this.disposables.push(
      this.spriteTex,
      this.fallbackAlbedo,
      this.fallbackDepth,
      this.fallbackNormal,
    );

    this.preloadAllZones();

    // Primary Depth-Displaced, Normal-Mapped Diorama Surface (10% overscan `26.4 × 14.85`)
    const lightPosArr = Array.from({ length: MAX_LIGHTS }, () => new THREE.Vector3());
    const lightColArr = Array.from({ length: MAX_LIGHTS }, () => new THREE.Color());
    const lightRadArr = new Array<number>(MAX_LIGHTS).fill(0);

    this.dioramaMat = new THREE.ShaderMaterial({
      uniforms: {
        uAlbedo: { value: this.fallbackAlbedo },
        uDepth: { value: this.fallbackDepth },
        uNormal: { value: this.fallbackNormal },
        uDispScale: { value: 2.8 },
        uTime: { value: 0 },
        uAmbientColor: { value: new THREE.Color(0x6b94ad) },
        uAmbientIntensity: { value: 0.72 },
        uLightPos: { value: lightPosArr },
        uLightColor: { value: lightColArr },
        uLightRadius: { value: lightRadArr },
        uWaterRect: { value: new THREE.Vector4(0, 0, 0, 0) },
        uWaterTint: { value: new THREE.Color(0xa6dce8) },
        uWaterShimmer: { value: 0.7 },
        uFlashback: { value: 0 },
        uPossession: { value: 0 },
      },
      vertexShader: DioramaVertexShader,
      fragmentShader: DioramaFragmentShader,
    });
    const dGeo = new THREE.PlaneGeometry(DIORAMA_WIDTH * 1.1, DIORAMA_HEIGHT * 1.1, 192, 108);
    this.dioramaMesh = new THREE.Mesh(dGeo, this.dioramaMat);
    this.dioramaMesh.name = 'diorama_stage';
    this.scene.add(this.dioramaMesh);
    this.walkableMeshes.push(this.dioramaMesh);
    this.disposables.push(dGeo, this.dioramaMat);

    // Foreground Edge-Feathered Parallax Silhouette Plane (`z = +2.35`, outer corner framing only)
    this.fgMat = new THREE.ShaderMaterial({
      uniforms: {
        uMap: { value: this.fallbackAlbedo },
        uTint: { value: new THREE.Color(0x0b161d) },
        uOpacity: { value: 0.55 },
      },
      vertexShader: FeatheredFgShader.vertexShader,
      fragmentShader: FeatheredFgShader.fragmentShader,
      transparent: true,
      depthWrite: false,
    });
    const fgGeo = new THREE.PlaneGeometry(11.5, 5.8);
    this.fgMesh = new THREE.Mesh(fgGeo, this.fgMat);
    this.fgMesh.position.set(-7.6, -4.1, 2.35);
    this.fgMesh.renderOrder = 20;
    this.scene.add(this.fgMesh);
    this.disposables.push(fgGeo, this.fgMat);

    // Build Atmospheric Zone Overlay Groups
    const fc = this.buildFerryCoveOverlays();
    this.lighthouseHalo = fc.lighthouseHalo;
    this.bonfireEmbers = fc.embers;
    this.bonfireGlow = fc.bonfireGlow;
    this.skipStone = fc.skipStone;

    const pt = this.buildPineTrailOverlays();
    this.pineFireflies = pt.fireflies;

    const sc = this.buildSeaCavesOverlays();
    this.riftYellowTri = sc.yellowTri;
    this.riftYellowHalo = sc.yellowHalo;
    this.riftCrimsonCrack = sc.crimsonCrack;
    this.riftCrimsonMat = sc.crimsonMat;
    this.riftEmeraldPlane = sc.emeraldPlane;
    this.riftEmeraldMat = sc.emeraldMat;
    this.riftCornerTris = sc.cornerTris;
    this.riftSparks = sc.sparks;

    const rv = this.buildViaductOverlays();
    this.loopHazeMesh = rv.loopHazeMesh;
    this.loopHazeMat = rv.loopHazeMat;
    this.beaconHalo = rv.beaconHalo;
    this.doorGlowHalo = rv.doorGlowHalo;

    const bk = this.buildBunkerOverlays();
    this.tubeHalo = bk.tubeHalo;

    this.setActiveZone('ferry_cove');
    this.setRiftStage(1);
  }

  private preloadAllZones(): void {
    const loader = new THREE.TextureLoader();
    const setupTex = (tex: THREE.Texture, srgb: boolean): THREE.Texture => {
      tex.colorSpace = srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace;
      tex.wrapS = THREE.ClampToEdgeWrapping;
      tex.wrapT = THREE.ClampToEdgeWrapping;
      tex.anisotropy = 4;
      return tex;
    };

    (Object.keys(DIORAMA_ZONES) as DioramaZoneId[]).forEach((zId) => {
      const spec = DIORAMA_ZONES[zId];
      const bundle: ZoneTexBundle = {
        albedo: this.fallbackAlbedo,
        depth: this.fallbackDepth,
        normal: this.fallbackNormal,
        fg: null,
      };
      this.zoneBundles.set(zId, bundle);

      loader.load(spec.bgPath, (t) => {
        bundle.albedo = setupTex(t, true);
        if (this.activeZoneId === zId) this.applyZoneTextures(zId);
      });
      loader.load(spec.depthPath, (t) => {
        bundle.depth = setupTex(t, false);
        if (this.activeZoneId === zId) this.applyZoneTextures(zId);
      });
      loader.load(spec.normalPath, (t) => {
        bundle.normal = setupTex(t, false);
        if (this.activeZoneId === zId) this.applyZoneTextures(zId);
      });
      if (spec.fgPath) {
        loader.load(spec.fgPath, (t) => {
          bundle.fg = setupTex(t, true);
          if (this.activeZoneId === zId) this.applyZoneTextures(zId);
        });
      }
    });
  }

  private applyZoneTextures(zId: DioramaZoneId): void {
    const bundle = this.zoneBundles.get(zId);
    const spec = DIORAMA_ZONES[zId];
    if (!bundle) return;

    this.dioramaMat.uniforms.uAlbedo.value = bundle.albedo;
    this.dioramaMat.uniforms.uDepth.value = bundle.depth;
    this.dioramaMat.uniforms.uNormal.value = bundle.normal;
    this.dioramaMat.uniforms.uAmbientColor.value.set(spec.ambientColor);
    this.dioramaMat.uniforms.uAmbientIntensity.value = spec.ambientIntensity;
    this.dioramaMat.uniforms.uWaterRect.value.set(...spec.waterRect);

    if (spec.fgPath && bundle.fg) {
      this.fgMesh.visible = true;
      this.fgMat.uniforms.uMap.value = bundle.fg;
      if (spec.fgAnchor === 'bottom') {
        this.fgMesh.scale.set(1.25, 0.92, 1);
        this.fgMesh.position.set(5.4, -4.45, 2.35);
      } else {
        this.fgMesh.scale.set(0.92, 0.92, 1);
        this.fgMesh.position.set(-7.9, -4.2, 2.35);
      }
    } else {
      this.fgMesh.visible = false;
    }
  }

  private buildFerryCoveOverlays(): {
    lighthouseHalo: THREE.Sprite;
    embers: THREE.Points;
    bonfireGlow: THREE.Sprite;
    skipStone: THREE.Mesh;
  } {
    this.scene.add(this.ferryGroup);

    // Lighthouse volumetric sweep beam anchored right at painted lighthouse lantern `(0.618, 0.320)`
    const lh = uvToWorld(0.618, 0.32);
    const lighthouseHalo = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.spriteTex,
        color: 0xffe48e,
        transparent: true,
        opacity: 0.78,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    lighthouseHalo.scale.set(1.9, 1.9, 1);
    lighthouseHalo.position.set(lh.x, lh.y, 0.45);
    this.ferryGroup.add(lighthouseHalo);

    this.lighthousePivot.position.set(lh.x, lh.y, 0.42);
    this.ferryGroup.add(this.lighthousePivot);

    const beamGeo = new THREE.CylinderGeometry(0.18, 2.2, 12.5, 20, 1, true);
    beamGeo.translate(0, -6.25, 0);
    beamGeo.rotateZ(Math.PI * 0.5);
    const beamMat = new THREE.ShaderMaterial({
      uniforms: {
        uTime: { value: 0 },
        uColor: { value: new THREE.Color(0xf5da82) },
        uOpacity: { value: 0.22 },
      },
      vertexShader: VolumetricBeamShader.vertexShader,
      fragmentShader: VolumetricBeamShader.fragmentShader,
      transparent: true,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const beamMesh = new THREE.Mesh(beamGeo, beamMat);
    beamMesh.rotation.z = 0.22;
    this.lighthousePivot.add(beamMesh);
    this.disposables.push(beamGeo, beamMat);

    // Left-shore bonfire embers & warm glow anchored at `(0.065, 0.695)`
    const bf = uvToWorld(0.065, 0.695);
    const bonfireGlow = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.spriteTex,
        color: 0xff8530,
        transparent: true,
        opacity: 0.85,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    bonfireGlow.scale.set(2.4, 2.0, 1);
    bonfireGlow.position.set(bf.x, bf.y + 0.35, CHAR_Z - 0.08);
    this.ferryGroup.add(bonfireGlow);

    const eCount = 26;
    const ePos = new Float32Array(eCount * 3);
    for (let i = 0; i < eCount; i++) {
      this.emberSeeds.push({
        speed: 0.65 + Math.random() * 0.9,
        phase: Math.random() * 6.28,
        radius: 0.1 + Math.random() * 0.42,
      });
    }
    const eGeo = new THREE.BufferGeometry();
    eGeo.setAttribute('position', new THREE.BufferAttribute(ePos, 3));
    const eMat = new THREE.PointsMaterial({
      size: 0.22,
      map: this.spriteTex,
      color: 0xffaa44,
      transparent: true,
      opacity: 0.9,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const embers = new THREE.Points(eGeo, eMat);
    embers.position.set(bf.x, bf.y + 0.1, CHAR_Z - 0.05);
    this.ferryGroup.add(embers);
    this.disposables.push(eGeo, eMat);

    // Rock-skipping stone + expanding bay ripples at `(0.505, 0.690) -> (0.56, 0.56)`
    const skipStone = new THREE.Mesh(
      new THREE.SphereGeometry(0.08, 8, 6),
      new THREE.MeshBasicMaterial({ color: 0xb6c6cc }),
    );
    skipStone.scale.set(1.3, 0.45, 1.0);
    skipStone.visible = false;
    this.ferryGroup.add(skipStone);

    for (let i = 0; i < 4; i++) {
      const rGeo = new THREE.RingGeometry(0.14, 0.2, 24);
      const rMesh = new THREE.Mesh(
        rGeo,
        new THREE.MeshBasicMaterial({
          color: 0x9ad8e8,
          transparent: true,
          opacity: 0,
          side: THREE.DoubleSide,
          depthWrite: false,
        }),
      );
      rMesh.scale.set(1.6, 0.45, 1);
      rMesh.visible = false;
      this.ferryGroup.add(rMesh);
      this.skipRipples.push(rMesh);
    }

    return { lighthouseHalo, embers, bonfireGlow, skipStone };
  }

  private buildPineTrailOverlays(): { fireflies: THREE.Points } {
    this.scene.add(this.pineGroup);

    const fCount = 24;
    const pos = new Float32Array(fCount * 3);
    for (let i = 0; i < fCount; i++) {
      const u = 0.06 + (i / fCount) * 0.88;
      const v = 0.4 + Math.random() * 0.34;
      const w = uvToWorld(u, v);
      this.pineSeeds.push({ bx: w.x, by: w.y, phase: Math.random() * 6.28 });
      pos[i * 3] = w.x;
      pos[i * 3 + 1] = w.y;
      pos[i * 3 + 2] = CHAR_Z + 0.15;
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
    const mat = new THREE.PointsMaterial({
      size: 0.2,
      map: this.spriteTex,
      color: 0x7cf2d6,
      transparent: true,
      opacity: 0.65,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const fireflies = new THREE.Points(geo, mat);
    this.pineGroup.add(fireflies);
    this.disposables.push(geo, mat);
    return { fireflies };
  }

  private buildSeaCavesOverlays(): {
    yellowTri: THREE.LineLoop;
    yellowHalo: THREE.Sprite;
    crimsonCrack: THREE.Mesh;
    crimsonMat: THREE.ShaderMaterial;
    emeraldPlane: THREE.Mesh;
    emeraldMat: THREE.ShaderMaterial;
    cornerTris: THREE.LineLoop[];
    sparks: THREE.Points;
  } {
    this.scene.add(this.cavesGroup);

    // Anchor 3-stage rift directly over painted central cavern arch `(0.54, 0.47)`
    const rc = uvToWorld(0.54, 0.47);
    this.riftGroup.position.set(rc.x, rc.y, CHAR_Z - 0.12);
    this.cavesGroup.add(this.riftGroup);

    const yellowTri = new THREE.LineLoop(
      new THREE.BufferGeometry().setFromPoints([
        new THREE.Vector3(0, 0.68, 0),
        new THREE.Vector3(-0.58, -0.34, 0),
        new THREE.Vector3(0.58, -0.34, 0),
      ]),
      new THREE.LineBasicMaterial({ color: 0xf6de74, transparent: true, opacity: 0.95 }),
    );
    this.riftGroup.add(yellowTri);

    const yellowHalo = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.spriteTex,
        color: 0xf2cf62,
        transparent: true,
        opacity: 0.62,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    yellowHalo.scale.set(2.4, 2.4, 1);
    this.riftGroup.add(yellowHalo);

    const crimsonMat = new THREE.ShaderMaterial({
      uniforms: { uTime: { value: 0 } },
      vertexShader: CrimsonTearShader.vertexShader,
      fragmentShader: CrimsonTearShader.fragmentShader,
      transparent: true,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const crimsonCrack = new THREE.Mesh(new THREE.PlaneGeometry(1.75, 3.6), crimsonMat);
    this.riftGroup.add(crimsonCrack);

    const emeraldMat = new THREE.ShaderMaterial({
      uniforms: { uTime: { value: 0 } },
      vertexShader: EmeraldRiftPlasmaShader.vertexShader,
      fragmentShader: EmeraldRiftPlasmaShader.fragmentShader,
      transparent: true,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const emeraldPlane = new THREE.Mesh(new THREE.PlaneGeometry(4.1, 3.9), emeraldMat);
    this.riftGroup.add(emeraldPlane);

    const cornerTris: THREE.LineLoop[] = [];
    const cGeo = new THREE.BufferGeometry().setFromPoints([
      new THREE.Vector3(0, 0.34, 0.04),
      new THREE.Vector3(-0.3, -0.2, 0.04),
      new THREE.Vector3(0.3, -0.2, 0.04),
    ]);
    for (const [ox, oy] of [
      [0, 1.72],
      [-1.58, -1.25],
      [1.58, -1.25],
    ]) {
      const loop = new THREE.LineLoop(
        cGeo,
        new THREE.LineBasicMaterial({ color: 0xffb340, transparent: true, opacity: 0.98 }),
      );
      loop.position.set(ox, oy, 0.04);
      this.riftGroup.add(loop);
      cornerTris.push(loop);
    }

    const sCount = 26;
    const sPos = new Float32Array(sCount * 3);
    for (let i = 0; i < sCount; i++) {
      this.riftSparkSeeds.push({
        speed: 0.7 + Math.random() * 1.1,
        phase: Math.random() * 6.28,
        rx: (Math.random() - 0.5) * 2.8,
      });
    }
    const sGeo = new THREE.BufferGeometry();
    sGeo.setAttribute('position', new THREE.BufferAttribute(sPos, 3));
    const sMat = new THREE.PointsMaterial({
      size: 0.22,
      map: this.spriteTex,
      color: 0x38f2c8,
      transparent: true,
      opacity: 0.88,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const sparks = new THREE.Points(sGeo, sMat);
    this.riftGroup.add(sparks);
    this.disposables.push(crimsonMat, emeraldMat, sGeo, sMat);

    return {
      yellowTri,
      yellowHalo,
      crimsonCrack,
      crimsonMat,
      emeraldPlane,
      emeraldMat,
      cornerTris,
      sparks,
    };
  }

  private buildViaductOverlays(): {
    loopHazeMesh: THREE.Mesh;
    loopHazeMat: THREE.ShaderMaterial;
    beaconHalo: THREE.Sprite;
    doorGlowHalo: THREE.Sprite;
  } {
    this.scene.add(this.viaductGroup);
    const spec = DIORAMA_ZONES.relay_viaduct;

    // Soft warm flickering halos directly on the 5 painted wrought-iron streetlamps
    spec.lights.forEach((l, idx) => {
      if (!l.id.startsWith('lamp_')) return;
      const w = uvToWorld(l.u, l.v);
      const sp = new THREE.Sprite(
        new THREE.SpriteMaterial({
          map: this.spriteTex,
          color: 0xf4a64a,
          transparent: true,
          opacity: 0.46,
          blending: THREE.AdditiveBlending,
          depthWrite: false,
          depthTest: false,
        }),
      );
      sp.scale.set(1.18, 1.18, 1);
      sp.position.set(w.x, w.y, 0.14);
      sp.renderOrder = 5;
      this.viaductGroup.add(sp);
      this.lampHalos.push({ sprite: sp, phase: idx * 1.4 });
    });

    // Subtle eerie chronal VHS refraction haze hovering over central arch `(0.46, 0.50)`
    const lc = uvToWorld(0.46, 0.48);
    const loopHazeMat = new THREE.ShaderMaterial({
      uniforms: { uTime: { value: 0 }, uLocked: { value: 0 } },
      vertexShader: ViaductHazeShader.vertexShader,
      fragmentShader: ViaductHazeShader.fragmentShader,
      transparent: true,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const loopHazeMesh = new THREE.Mesh(new THREE.PlaneGeometry(2.8, 3.2), loopHazeMat);
    loopHazeMesh.position.set(lc.x, lc.y, CHAR_Z - 0.14);
    this.viaductGroup.add(loopHazeMesh);
    this.disposables.push(loopHazeMat);

    // Radio tower blinking crimson aircraft beacon `(0.838, 0.055)` & doorway glow `(0.892, 0.518)`
    const tb = uvToWorld(0.838, 0.055);
    const beaconHalo = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.spriteTex,
        color: 0xe02e24,
        transparent: true,
        opacity: 0.85,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    beaconHalo.scale.set(1.5, 1.5, 1);
    beaconHalo.position.set(tb.x, tb.y, 0.45);
    this.viaductGroup.add(beaconHalo);

    const dg = uvToWorld(0.892, 0.518);
    const doorGlowHalo = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.spriteTex,
        color: 0x7ce0f4,
        transparent: true,
        opacity: 0.55,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    doorGlowHalo.scale.set(2.2, 2.8, 1);
    doorGlowHalo.position.set(dg.x, dg.y, 0.45);
    this.viaductGroup.add(doorGlowHalo);

    return { loopHazeMesh, loopHazeMat, beaconHalo, doorGlowHalo };
  }

  private buildBunkerOverlays(): { tubeHalo: THREE.Sprite } {
    this.scene.add(this.bunkerGroup);

    // Soft diagonal volumetric moonlit dust shafts from the 7 tall steel windows
    const shaftUs = [0.242, 0.338, 0.454, 0.545, 0.662, 0.756, 0.86];
    const shaftGeo = new THREE.CylinderGeometry(0.45, 1.15, 5.2, 12, 1, true);
    shaftGeo.translate(0, -2.6, 0);
    const shaftMat = new THREE.ShaderMaterial({
      uniforms: {
        uTime: { value: 0 },
        uColor: { value: new THREE.Color(0x9acae0) },
        uOpacity: { value: 0.14 },
      },
      vertexShader: VolumetricBeamShader.vertexShader,
      fragmentShader: VolumetricBeamShader.fragmentShader,
      transparent: true,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    for (const u of shaftUs) {
      const wp = uvToWorld(u, 0.58);
      const mesh = new THREE.Mesh(shaftGeo, shaftMat);
      mesh.position.set(wp.x, wp.y, 0.45);
      mesh.rotation.z = -0.22;
      mesh.rotation.x = 0.28;
      this.bunkerGroup.add(mesh);
    }
    this.disposables.push(shaftGeo, shaftMat);

    // Warm amber vacuum-tube & CRT glow directly on painted 1947 radio console `(0.790, 0.705)`
    const tv = uvToWorld(0.79, 0.705);
    const tubeHalo = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.spriteTex,
        color: 0xf4a842,
        transparent: true,
        opacity: 0.72,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
    );
    tubeHalo.scale.set(2.4, 1.8, 1);
    tubeHalo.position.set(tv.x, tv.y, 0.48);
    this.bunkerGroup.add(tubeHalo);

    return { tubeHalo };
  }

  private rebuildInteractables(): void {
    this.interactables.length = 0;
    const spec = DIORAMA_ZONES[this.activeZoneId];
    for (const item of spec.interactables) {
      const wp = uvToWorld(item.u, item.v);
      const bp = uvToWorld(item.u, item.v + (item.badgeVOffset ?? -0.15));
      this.interactables.push({
        id: item.id,
        label: item.label,
        actionHint: item.actionHint,
        worldPos: new THREE.Vector3(wp.x, wp.y, CHAR_Z),
        badgePos: new THREE.Vector3(bp.x, bp.y, CHAR_Z),
        radius: item.radius,
        zone: spec.id,
        kind: item.kind,
        targetX: wp.x,
      });
    }
  }

  public setActiveZone(zoneId: DioramaZoneId | string): void {
    const norm = normalizeZoneId(zoneId);
    this.activeZoneId = norm;
    this.applyZoneTextures(norm);
    this.rebuildInteractables();

    this.ferryGroup.visible = norm === 'ferry_cove';
    this.pineGroup.visible = norm === 'pine_trail';
    this.cavesGroup.visible = norm === 'sea_caves';
    this.viaductGroup.visible = norm === 'relay_viaduct';
    this.bunkerGroup.visible = norm === 'bunker_interior';
  }

  public getActiveZoneId(): DioramaZoneId {
    return this.activeZoneId;
  }

  public getActiveZoneSpec(): DioramaZoneSpec {
    return DIORAMA_ZONES[this.activeZoneId];
  }

  public getZone(_x?: number): DioramaZoneId {
    return this.activeZoneId;
  }

  public getGroundY(x: number): number {
    const spec = DIORAMA_ZONES[this.activeZoneId];
    return sampleFloorPoint(spec, worldXToU(x)).y;
  }

  public getTerrainPoint(x: number): TerrainSample {
    const spec = DIORAMA_ZONES[this.activeZoneId];
    const fp = sampleFloorPoint(spec, worldXToU(x));
    return {
      x: fp.x,
      y: fp.y,
      z: CHAR_Z,
      slope: fp.slope,
      surface: spec.surface,
      zone: spec.id,
      camTargetY: 0,
      camDist: 17.8,
      fogDensity: 0,
    };
  }

  public getAmbientLightSpec(): { color: THREE.Color; intensity: number } {
    const spec = DIORAMA_ZONES[this.activeZoneId];
    const col = new THREE.Color(spec.ambientColor);
    if (this.flashbackMix > 0.01) col.lerp(new THREE.Color(0xf6c978), this.flashbackMix * 0.65);
    if (this.possessionMix > 0.01) col.lerp(new THREE.Color(0xd9383a), this.possessionMix * 0.68);
    return {
      color: col,
      intensity: spec.ambientIntensity + this.flashbackMix * 0.25,
    };
  }

  public getActiveDynamicLights(): DynamicLight3D[] {
    return this.liveLights;
  }

  public raycastGroundX(ndcX: number, ndcY: number, camera: THREE.Camera): number | null {
    const raycaster = new THREE.Raycaster();
    raycaster.setFromCamera(new THREE.Vector2(ndcX, ndcY), camera);
    const hit = new THREE.Vector3();
    if (!raycaster.ray.intersectPlane(this.rayPlane, hit)) {
      return null;
    }
    const spec = DIORAMA_ZONES[this.activeZoneId];
    const minX = uToWorldX(spec.walkSpan[0]);
    const maxX = uToWorldX(spec.walkSpan[1]);
    return THREE.MathUtils.clamp(hit.x, minX, maxX);
  }

  public setHoverInteractable(_id: string | null): void {
    // Handled cleanly via projected HUD highlight & rig ring
  }

  public setRiftStage(stage: 0 | 1 | 2 | 3 | 4): void {
    this.riftStage = stage;
  }

  public setBonfireLit(lit: boolean): void {
    this.bonfireLit = lit;
  }

  public setViaductLoopActive(active: boolean): void {
    this.loopActive = active;
  }

  public setLoopAnomalyActive(active: boolean): void {
    this.loopActive = active;
  }

  public setBunkerDoorOpen(_open: boolean): void {
    // Door glow shifts cleanly in viaduct view
  }

  public setFlashbackMix(mix: number): void {
    this.flashbackMix = THREE.MathUtils.clamp(mix, 0, 1);
  }

  public setPossessionMix(mix: number): void {
    this.possessionMix = THREE.MathUtils.clamp(mix, 0, 1);
  }

  public setRadioGlow(
    active: boolean,
    pos: THREE.Vector3,
    color: THREE.ColorRepresentation = 0x38f2c8,
  ): void {
    this.radioGlowActive = active;
    this.radioGlowPos.copy(pos);
    this.radioGlowColor.set(color);
  }

  public triggerRockSkip(_origin?: THREE.Vector3): void {
    this.skipTimer = 0;
  }

  public update(
    dt: number,
    elapsed: number,
    _playerX: number,
    radioOpen: boolean,
    radioFreqTenths: number,
    possession: number,
    flashback: number,
  ): void {
    const safeDt = Math.max(1 / 240, Math.min(0.1, dt));
    this.possessionMix = possession;
    this.flashbackMix = flashback;

    const spec = DIORAMA_ZONES[this.activeZoneId];
    this.dioramaMat.uniforms.uTime.value = elapsed;
    this.dioramaMat.uniforms.uFlashback.value = flashback;
    this.dioramaMat.uniforms.uPossession.value = possession;

    // Possession switches Bunker floor water puddle ripple on
    if (this.activeZoneId === 'bunker_interior' && spec.possessionWaterRect && possession > 0.05) {
      this.dioramaMat.uniforms.uWaterRect.value.set(...spec.possessionWaterRect);
      this.dioramaMat.uniforms.uWaterTint.value.setHex(0xe83b42);
      this.dioramaMat.uniforms.uWaterShimmer.value = 1.2 * possession;
    } else {
      this.dioramaMat.uniforms.uWaterRect.value.set(...spec.waterRect);
      const riftGreen = this.activeZoneId === 'sea_caves' && this.riftStage >= 3;
      this.dioramaMat.uniforms.uWaterTint.value.setHex(riftGreen ? 0x29ffb2 : 0xa6dce8);
      this.dioramaMat.uniforms.uWaterShimmer.value = riftGreen ? 1.35 : 0.72;
    }

    // Build up to 6 live dynamic lights for BOTH relief shader & character relighting
    const collected: DynamicLight3D[] = [];
    for (let i = 0; i < spec.lights.length; i++) {
      const l = spec.lights[i];
      if (l.id === 'shore_bonfire' && !this.bonfireLit) continue;
      const wp = uvToWorld(l.u, l.v);
      const flick = l.flicker
        ? 0.85 + Math.sin(elapsed * 11.3 + i * 2.1) * 0.12 + Math.cos(elapsed * 19.7 + i) * 0.06
        : 1.0;
      collected.push({
        position: new THREE.Vector3(wp.x, wp.y, 0.9),
        color: new THREE.Color(l.color),
        intensity: l.intensity * flick,
        radius: l.radius,
      });
    }

    // Dynamic Sea Caves Rift spill light (crimson Stage 2 -> neon-emerald Stage 3!)
    if (this.activeZoneId === 'sea_caves') {
      const rc = uvToWorld(0.54, 0.47);
      const st = this.riftStage;
      const rCol = st <= 1 ? 0xf6de74 : st === 2 ? 0xff2a38 : 0x22ff9a;
      const rInt = st <= 1 ? 0.45 : st === 2 ? 1.4 + Math.sin(elapsed * 18) * 0.3 : 2.15;
      collected.unshift({
        position: new THREE.Vector3(rc.x, rc.y, 1.35),
        color: new THREE.Color(rCol),
        intensity: rInt,
        radius: st >= 3 ? 11.0 : 7.5,
      });
    }

    // Pocket Radio hand glow illuminates Maren & nearby stone/wood relief
    if (this.radioGlowActive) {
      collected.unshift({
        position: this.radioGlowPos.clone(),
        color: this.radioGlowColor.clone(),
        intensity: 1.15,
        radius: 3.8,
      });
    }

    this.liveLights = collected.slice(0, MAX_LIGHTS);
    const posArr = this.dioramaMat.uniforms.uLightPos.value as THREE.Vector3[];
    const colArr = this.dioramaMat.uniforms.uLightColor.value as THREE.Color[];
    const radArr = this.dioramaMat.uniforms.uLightRadius.value as number[];
    for (let i = 0; i < MAX_LIGHTS; i++) {
      const dl = this.liveLights[i];
      if (dl) {
        posArr[i].copy(dl.position);
        colArr[i].copy(dl.color as THREE.Color).multiplyScalar(dl.intensity);
        radArr[i] = dl.radius;
      } else {
        radArr[i] = 0;
      }
    }

    // Zone-specific animations
    if (this.activeZoneId === 'ferry_cove') {
      const sweepAngle = Math.sin(elapsed * 0.55) * 0.28 - 0.12;
      this.lighthousePivot.rotation.z = sweepAngle;
      this.lighthouseHalo.material.opacity = 0.72 + Math.sin(elapsed * 2.5) * 0.12;

      this.bonfireEmbers.visible = this.bonfireLit;
      this.bonfireGlow.visible = this.bonfireLit;
      if (this.bonfireLit) {
        const sc = 2.2 + Math.sin(elapsed * 14) * 0.28;
        this.bonfireGlow.scale.set(sc, sc * 0.85, 1);
        const attr = this.bonfireEmbers.geometry.getAttribute('position') as THREE.BufferAttribute;
        for (let i = 0; i < this.emberSeeds.length; i++) {
          const s = this.emberSeeds[i];
          const y = (elapsed * s.speed + s.phase) % 1.9;
          attr.setXYZ(
            i,
            Math.sin(elapsed * 2.6 + s.phase) * s.radius,
            y,
            Math.cos(elapsed * 2.2 + s.phase) * 0.12,
          );
        }
        attr.needsUpdate = true;
      }

      if (this.skipTimer >= 0) {
        this.skipTimer += safeDt * 0.95;
        const t = this.skipTimer;
        if (t >= 1) {
          this.skipTimer = -1;
          this.skipStone.visible = false;
          for (const r of this.skipRipples) r.visible = false;
        } else {
          const p0 = uvToWorld(0.505, 0.69);
          const p1 = uvToWorld(0.61, 0.54);
          const sx = THREE.MathUtils.lerp(p0.x, p1.x, t);
          const sy =
            THREE.MathUtils.lerp(p0.y + 0.2, p1.y, t) +
            Math.abs(Math.sin(t * Math.PI * 4)) * (1 - t) * 0.65;
          this.skipStone.visible = true;
          this.skipStone.position.set(sx, sy, CHAR_Z - 0.1);
          for (let i = 0; i < this.skipRipples.length; i++) {
            const ht = (i + 0.5) / 4;
            const r = this.skipRipples[i];
            if (t >= ht) {
              const age = t - ht;
              r.visible = true;
              r.position.set(
                THREE.MathUtils.lerp(p0.x, p1.x, ht),
                THREE.MathUtils.lerp(p0.y + 0.15, p1.y, ht),
                CHAR_Z - 0.12,
              );
              const sc = 0.6 + age * 4.5;
              r.scale.set(sc * 1.4, sc * 0.45, 1);
              (r.material as THREE.MeshBasicMaterial).opacity = Math.max(0, 0.72 - age * 1.6);
            } else {
              r.visible = false;
            }
          }
        }
      }
    } else if (this.activeZoneId === 'pine_trail') {
      const attr = this.pineFireflies.geometry.getAttribute('position') as THREE.BufferAttribute;
      for (let i = 0; i < this.pineSeeds.length; i++) {
        const s = this.pineSeeds[i];
        attr.setXYZ(
          i,
          s.bx + Math.sin(elapsed * 0.7 + s.phase) * 0.45,
          s.by + Math.cos(elapsed * 1.05 + s.phase) * 0.28,
          CHAR_Z + 0.15,
        );
      }
      attr.needsUpdate = true;
    } else if (this.activeZoneId === 'sea_caves') {
      const st = this.riftStage;
      this.riftYellowTri.visible = st <= 1;
      this.riftYellowHalo.visible = st <= 1;
      if (st <= 1) {
        this.riftYellowTri.rotation.z = Math.sin(elapsed * 1.4) * 0.08;
        const sc = 0.94 + Math.sin(elapsed * 3.2) * 0.08;
        this.riftYellowTri.scale.set(sc, sc, 1);
      }

      this.riftCrimsonCrack.visible = st === 2;
      this.riftCrimsonMat.uniforms.uTime.value = elapsed;

      this.riftEmeraldPlane.visible = st >= 3;
      this.riftEmeraldMat.uniforms.uTime.value = elapsed;
      for (let i = 0; i < this.riftCornerTris.length; i++) {
        this.riftCornerTris[i].visible = st >= 3;
        this.riftCornerTris[i].rotation.z = elapsed * (i % 2 === 0 ? 1.8 : -1.8);
      }

      this.riftSparks.visible = st >= 2;
      const sAttr = this.riftSparks.geometry.getAttribute('position') as THREE.BufferAttribute;
      (this.riftSparks.material as THREE.PointsMaterial).color.setHex(
        st === 2 ? 0xff4455 : 0x38f2c8,
      );
      for (let i = 0; i < this.riftSparkSeeds.length; i++) {
        const sd = this.riftSparkSeeds[i];
        const y = ((elapsed * sd.speed + sd.phase) % 3.2) - 1.5;
        sAttr.setXYZ(i, sd.rx + Math.sin(elapsed * 2.1 + sd.phase) * 0.22, y, 0.08);
      }
      sAttr.needsUpdate = true;
    } else if (this.activeZoneId === 'relay_viaduct') {
      for (const lh of this.lampHalos) {
        lh.sprite.material.opacity = 0.42 + Math.sin(elapsed * 8.2 + lh.phase) * 0.1;
      }
      this.loopHazeMesh.visible = this.loopActive;
      if (this.loopActive) {
        this.loopHazeMat.uniforms.uTime.value = elapsed;
        const locked = radioOpen && Math.abs(radioFreqTenths - 989) <= 4;
        this.loopHazeMat.uniforms.uLocked.value = locked ? 1 : 0;
      }
      this.beaconHalo.material.opacity = Math.sin(elapsed * 3.1) > 0.2 ? 0.92 : 0.15;
      this.doorGlowHalo.material.opacity = 0.5 + Math.sin(elapsed * 2.4) * 0.08;
    } else if (this.activeZoneId === 'bunker_interior') {
      this.tubeHalo.material.opacity = 0.65 + Math.sin(elapsed * 7.5) * 0.12;
    }
  }

  public dispose(): void {
    for (const d of this.disposables) d.dispose();
  }
}
