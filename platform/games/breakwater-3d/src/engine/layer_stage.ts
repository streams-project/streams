import * as THREE from 'three';
import {
  DIORAMA_HEIGHT,
  DIORAMA_WIDTH,
  DIORAMA_ZONES,
  sampleFloorPoint,
  uToWorldX,
  type DioramaZoneId,
  type DioramaZoneSpec,
} from './dioramas.js';
import type { DynamicLight3D } from './rig.js';

export const STAGE_CAMERA_Z = 19.0;
export const CHARACTER_PLANE_Z = 0.72;
const MAX_LIGHTS = 6;

export interface LayerManifest {
  zFar?: number;
  zMid?: number;
  zWalk?: number;
  zOccluders?: number;
  zFg?: number;
  overscan?: number;
}

interface ZoneLayerSet {
  hasCustomLayers: boolean;
  far?: THREE.Texture;
  mid?: THREE.Texture;
  walk?: THREE.Texture;
  occluders?: THREE.Texture;
  fg?: THREE.Texture;
  manifest?: LayerManifest;
}

interface ReliefTexBundle {
  albedo: THREE.Texture;
  depth: THREE.Texture;
  normal: THREE.Texture;
  fg: THREE.Texture | null;
}

const ReliefVertexShader = /* glsl */ `
  uniform sampler2D uDepth;
  uniform float uDispScale;
  varying vec2 vImgUv;
  varying vec3 vWorldPos;

  void main() {
    vec2 imgUv = position.xy / vec2(${DIORAMA_WIDTH.toFixed(1)}, ${DIORAMA_HEIGHT.toFixed(1)}) + 0.5;
    vec2 cUv = clamp(imgUv, 0.0, 1.0);
    vImgUv = imgUv;

    float edgeFade = smoothstep(0.0, 0.04, min(min(cUv.x, 1.0 - cUv.x), min(cUv.y, 1.0 - cUv.y)));
    float d = texture2D(uDepth, cUv).r;
    float disp = (d - 0.45) * uDispScale * edgeFade;
    disp = min(disp, 0.52);

    vec3 displaced = position + vec3(0.0, 0.0, disp);
    vec4 wp = modelMatrix * vec4(displaced, 1.0);
    vWorldPos = wp.xyz;
    gl_Position = projectionMatrix * viewMatrix * wp;
  }
`;

const ReliefFragmentShader = /* glsl */ `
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

const PaintedLayerShader = {
  vertexShader: /* glsl */ `
    varying vec2 vUv;
    varying vec3 vWorldPos;
    void main() {
      vUv = uv;
      vec4 wp = modelMatrix * vec4(position, 1.0);
      vWorldPos = wp.xyz;
      gl_Position = projectionMatrix * viewMatrix * wp;
    }
  `,
  fragmentShader: /* glsl */ `
    uniform sampler2D uMap;
    uniform float uTime;
    uniform float uAlphaTest;
    uniform float uOpacity;
    uniform float uLightWeight;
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

    varying vec2 vUv;
    varying vec3 vWorldPos;

    void main() {
      float vTop = 1.0 - vUv.y;
      vec2 sampleUv = vUv;
      float wMask = 0.0;
      float shimmer = 0.0;

      if (uWaterShimmer > 0.001 && uWaterRect.z > uWaterRect.x && uWaterRect.w > uWaterRect.y) {
        float mx = smoothstep(uWaterRect.x, uWaterRect.x + 0.06, vUv.x)
                 * smoothstep(uWaterRect.z, uWaterRect.z - 0.06, vUv.x);
        float my = smoothstep(uWaterRect.y, uWaterRect.y + 0.06, vTop)
                 * smoothstep(uWaterRect.w, uWaterRect.w - 0.06, vTop);
        wMask = mx * my;
        if (wMask > 0.005) {
          float waveA = sin(vTop * 165.0 + sin(vUv.x * 14.0 + uTime * 1.1) * 2.4 - uTime * 1.8);
          float waveB = sin(vTop * 95.0 - sin(vUv.x * 9.0 - uTime * 0.85) * 1.8 + uTime * 1.2);
          shimmer = smoothstep(0.45, 0.98, waveA * 0.55 + waveB * 0.45) * wMask;
          sampleUv += vec2((waveA * 0.55 + waveB * 0.45) * 0.0007, waveB * 0.0004) * wMask;
        }
      }

      vec4 tex = texture2D(uMap, clamp(sampleUv, 0.0, 1.0));
      float alpha = tex.a * uOpacity;
      if (alpha < uAlphaTest) discard;

      vec3 accumLight = mix(vec3(0.88), uAmbientColor * (0.95 + uAmbientIntensity * 0.35), 0.32 * uLightWeight);
      if (uLightWeight > 0.01) {
        for (int i = 0; i < ${MAX_LIGHTS}; i++) {
          float rad = uLightRadius[i];
          if (rad > 0.01) {
            float dist = length(uLightPos[i] - vWorldPos);
            if (dist < rad) {
              float atten = pow(1.0 - dist / rad, 1.5);
              accumLight += uLightColor[i] * atten * 0.65 * uLightWeight;
            }
          }
        }
      }

      vec3 col = tex.rgb * accumLight;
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

function makeFlatTexture(r: number, g: number, b: number, a: number, srgb: boolean): THREE.DataTexture {
  const tex = new THREE.DataTexture(new Uint8Array([r, g, b, a]), 1, 1, THREE.RGBAFormat);
  tex.colorSpace = srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  tex.wrapS = THREE.ClampToEdgeWrapping;
  tex.wrapT = THREE.ClampToEdgeWrapping;
  tex.needsUpdate = true;
  return tex;
}

function makeLayerShaderMat(
  lightPosArr: THREE.Vector3[],
  lightColArr: THREE.Color[],
  lightRadArr: number[],
  fallbackTex: THREE.Texture,
  opts: { alphaTest: number; lightWeight: number; shimmer: number },
): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    uniforms: {
      uMap: { value: fallbackTex },
      uTime: { value: 0 },
      uAlphaTest: { value: opts.alphaTest },
      uOpacity: { value: 1.0 },
      uLightWeight: { value: opts.lightWeight },
      uAmbientColor: { value: new THREE.Color(0x6b94ad) },
      uAmbientIntensity: { value: 0.72 },
      uLightPos: { value: lightPosArr },
      uLightColor: { value: lightColArr },
      uLightRadius: { value: lightRadArr },
      uWaterRect: { value: new THREE.Vector4(0, 0, 0, 0) },
      uWaterTint: { value: new THREE.Color(0xa6dce8) },
      uWaterShimmer: { value: opts.shimmer },
      uFlashback: { value: 0 },
      uPossession: { value: 0 },
    },
    vertexShader: PaintedLayerShader.vertexShader,
    fragmentShader: PaintedLayerShader.fragmentShader,
    transparent: opts.alphaTest < 0.4,
    depthWrite: opts.alphaTest >= 0.4,
  });
}

/**
 * Multi-Layer 2.5D Z-Plane Stage + ShadowCatcher Floor (`LayerStage`).
 * Automatically hot-loads `assets/layers/<zone>/{00_far,01_mid,02_walk,03_front_occluders}.png`
 * whenever dropped into `assets/layers/`, falling back seamlessly to Depth-Anything-V2 relief dioramas
 * with zero HTTP 404 requests when custom layer folders are absent.
 */
export class LayerStage {
  public readonly root = new THREE.Group();
  public readonly walkableMeshes: THREE.Object3D[] = [];

  private activeZoneId: DioramaZoneId = 'ferry_cove';
  private reliefBundles = new Map<DioramaZoneId, ReliefTexBundle>();
  private customLayers = new Map<DioramaZoneId, ZoneLayerSet>();

  private fallbackAlbedo = makeFlatTexture(18, 34, 42, 255, true);
  private fallbackTransparent = makeFlatTexture(0, 0, 0, 0, true);
  private fallbackDepth = makeFlatTexture(115, 115, 115, 255, false);
  private fallbackNormal = makeFlatTexture(128, 128, 255, 255, false);

  private lightPosArr = Array.from({ length: MAX_LIGHTS }, () => new THREE.Vector3());
  private lightColArr = Array.from({ length: MAX_LIGHTS }, () => new THREE.Color());
  private lightRadArr = new Array<number>(MAX_LIGHTS).fill(0);

  // Depth-Displaced Relief Fallback Stage
  private reliefGroup = new THREE.Group();
  private reliefMat: THREE.ShaderMaterial;
  private reliefMesh: THREE.Mesh;
  private reliefFgMat: THREE.ShaderMaterial;
  private reliefFgMesh: THREE.Mesh;

  // Multi-Layer 2.5D Z-Plane Stage
  private multiGroup = new THREE.Group();
  private farMat: THREE.ShaderMaterial;
  private farMesh: THREE.Mesh;
  private midMat: THREE.ShaderMaterial;
  private midMesh: THREE.Mesh;
  private walkMat: THREE.ShaderMaterial;
  private walkMesh: THREE.Mesh;
  private occluderMat: THREE.ShaderMaterial;
  private occluderMesh: THREE.Mesh;
  private layerFgMat: THREE.ShaderMaterial;
  private layerFgMesh: THREE.Mesh;

  // Real 3D Shadow-Catcher Floor following active zone floorPoints
  private shadowCatcherMesh: THREE.Mesh;
  private shadowCatcherMat: THREE.ShadowMaterial;

  private disposables: Array<{ dispose: () => void }> = [];

  constructor() {
    this.disposables.push(
      this.fallbackAlbedo,
      this.fallbackTransparent,
      this.fallbackDepth,
      this.fallbackNormal,
    );

    // 1. Build Fallback Depth-Displaced, Normal-Mapped Diorama Stage
    this.reliefMat = new THREE.ShaderMaterial({
      uniforms: {
        uAlbedo: { value: this.fallbackAlbedo },
        uDepth: { value: this.fallbackDepth },
        uNormal: { value: this.fallbackNormal },
        uDispScale: { value: 2.8 },
        uTime: { value: 0 },
        uAmbientColor: { value: new THREE.Color(0x6b94ad) },
        uAmbientIntensity: { value: 0.72 },
        uLightPos: { value: this.lightPosArr },
        uLightColor: { value: this.lightColArr },
        uLightRadius: { value: this.lightRadArr },
        uWaterRect: { value: new THREE.Vector4(0, 0, 0, 0) },
        uWaterTint: { value: new THREE.Color(0xa6dce8) },
        uWaterShimmer: { value: 0.7 },
        uFlashback: { value: 0 },
        uPossession: { value: 0 },
      },
      vertexShader: ReliefVertexShader,
      fragmentShader: ReliefFragmentShader,
    });
    const rGeo = new THREE.PlaneGeometry(DIORAMA_WIDTH * 1.1, DIORAMA_HEIGHT * 1.1, 192, 108);
    this.reliefMesh = new THREE.Mesh(rGeo, this.reliefMat);
    this.reliefMesh.name = 'diorama_stage';
    this.reliefGroup.add(this.reliefMesh);

    this.reliefFgMat = new THREE.ShaderMaterial({
      uniforms: {
        uMap: { value: this.fallbackTransparent },
        uTint: { value: new THREE.Color(0x0b161d) },
        uOpacity: { value: 0.55 },
      },
      vertexShader: FeatheredFgShader.vertexShader,
      fragmentShader: FeatheredFgShader.fragmentShader,
      transparent: true,
      depthWrite: false,
    });
    const fgGeo = new THREE.PlaneGeometry(11.5, 5.8);
    this.reliefFgMesh = new THREE.Mesh(fgGeo, this.reliefFgMat);
    this.reliefFgMesh.position.set(-7.9, -4.2, 2.35);
    this.reliefFgMesh.renderOrder = 20;
    this.reliefGroup.add(this.reliefFgMesh);
    this.root.add(this.reliefGroup);
    this.disposables.push(rGeo, this.reliefMat, fgGeo, this.reliefFgMat);

    // 2. Build True Multi-Layer 2.5D Z-Planes (`z = -18.0`, `-7.5`, `-0.25`, `+1.15`, `+2.45`)
    this.farMat = makeLayerShaderMat(
      this.lightPosArr,
      this.lightColArr,
      this.lightRadArr,
      this.fallbackAlbedo,
      { alphaTest: 0.0, lightWeight: 0.25, shimmer: 0.35 },
    );
    this.midMat = makeLayerShaderMat(
      this.lightPosArr,
      this.lightColArr,
      this.lightRadArr,
      this.fallbackTransparent,
      { alphaTest: 0.02, lightWeight: 0.85, shimmer: 0.0 },
    );
    this.walkMat = makeLayerShaderMat(
      this.lightPosArr,
      this.lightColArr,
      this.lightRadArr,
      this.fallbackTransparent,
      { alphaTest: 0.05, lightWeight: 1.0, shimmer: 0.72 },
    );
    // Occluder plane renders with alphaTest 0.42 + depthWrite so characters behind it at z = 0.72 genuinely occlude!
    this.occluderMat = makeLayerShaderMat(
      this.lightPosArr,
      this.lightColArr,
      this.lightRadArr,
      this.fallbackTransparent,
      { alphaTest: 0.42, lightWeight: 0.9, shimmer: 0.0 },
    );
    this.layerFgMat = new THREE.ShaderMaterial({
      uniforms: {
        uMap: { value: this.fallbackTransparent },
        uTint: { value: new THREE.Color(0x0b161d) },
        uOpacity: { value: 0.62 },
      },
      vertexShader: FeatheredFgShader.vertexShader,
      fragmentShader: FeatheredFgShader.fragmentShader,
      transparent: true,
      depthWrite: false,
    });

    const planeGeo = new THREE.PlaneGeometry(DIORAMA_WIDTH, DIORAMA_HEIGHT);
    this.farMesh = new THREE.Mesh(planeGeo, this.farMat);
    this.midMesh = new THREE.Mesh(planeGeo, this.midMat);
    this.walkMesh = new THREE.Mesh(planeGeo, this.walkMat);
    this.occluderMesh = new THREE.Mesh(planeGeo, this.occluderMat);
    this.layerFgMesh = new THREE.Mesh(planeGeo, this.layerFgMat);

    this.farMesh.renderOrder = 0;
    this.midMesh.renderOrder = 2;
    this.walkMesh.renderOrder = 4;
    this.occluderMesh.renderOrder = 10;
    this.layerFgMesh.renderOrder = 20;

    this.applyLayerDepth(this.farMesh, -18.0, 1.12);
    this.applyLayerDepth(this.midMesh, -7.5, 1.1);
    this.applyLayerDepth(this.walkMesh, -0.25, 1.08);
    this.applyLayerDepth(this.occluderMesh, 1.15, 1.08);
    this.applyLayerDepth(this.layerFgMesh, 2.45, 1.06);

    this.multiGroup.add(
      this.farMesh,
      this.midMesh,
      this.walkMesh,
      this.occluderMesh,
      this.layerFgMesh,
    );
    this.multiGroup.visible = false;
    this.root.add(this.multiGroup);
    this.disposables.push(
      planeGeo,
      this.farMat,
      this.midMat,
      this.walkMat,
      this.occluderMat,
      this.layerFgMat,
    );

    // 3. Real 3D ShadowCatcher floor receiving soft character PCFSoftShadows (`opacity = 0.42`)
    this.shadowCatcherMat = new THREE.ShadowMaterial({ opacity: 0.42 });
    this.shadowCatcherMesh = new THREE.Mesh(new THREE.BufferGeometry(), this.shadowCatcherMat);
    this.shadowCatcherMesh.receiveShadow = true;
    this.shadowCatcherMesh.renderOrder = 5;
    this.root.add(this.shadowCatcherMesh);
    this.disposables.push(this.shadowCatcherMat);

    this.walkableMeshes.push(this.reliefMesh, this.walkMesh, this.shadowCatcherMesh);

    this.preloadReliefBundles();
    void this.discoverDroppedCustomLayers();
    this.rebuildShadowCatcher('ferry_cove');
  }

  private applyLayerDepth(mesh: THREE.Mesh, z: number, overscan: number): void {
    const perspScale = (STAGE_CAMERA_Z - z) / STAGE_CAMERA_Z;
    mesh.position.set(0, 0, z);
    mesh.scale.set(perspScale * overscan, perspScale * overscan, 1);
  }

  private preloadReliefBundles(): void {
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
      const bundle: ReliefTexBundle = {
        albedo: this.fallbackAlbedo,
        depth: this.fallbackDepth,
        normal: this.fallbackNormal,
        fg: null,
      };
      this.reliefBundles.set(zId, bundle);

      loader.load(spec.bgPath, (t) => {
        bundle.albedo = setupTex(t, true);
        if (this.activeZoneId === zId) this.applyZoneMaterials(zId);
      });
      loader.load(spec.depthPath, (t) => {
        bundle.depth = setupTex(t, false);
        if (this.activeZoneId === zId) this.applyZoneMaterials(zId);
      });
      loader.load(spec.normalPath, (t) => {
        bundle.normal = setupTex(t, false);
        if (this.activeZoneId === zId) this.applyZoneMaterials(zId);
      });
      if (spec.fgPath) {
        loader.load(spec.fgPath, (t) => {
          bundle.fg = setupTex(t, true);
          if (this.activeZoneId === zId) this.applyZoneMaterials(zId);
        });
      }
    });
  }

  /**
   * Checks `assets/layers/` via HTTP 200 directory listing (zero 404 requests!) so any
   * `<zone>/{00_far,01_mid,02_walk,03_front_occluders}.{png,webp}` dropped in auto-loads cleanly.
   * User-supplied `.png` layers automatically take precedence over L4 LaMa `.webp` layers!
   */
  private async discoverDroppedCustomLayers(): Promise<void> {
    if (typeof fetch !== 'function') return;
    try {
      const res = await fetch('assets/layers/');
      if (!res.ok) return;
      const html = await res.text();
      const loader = new THREE.TextureLoader();

      for (const zId of Object.keys(DIORAMA_ZONES) as DioramaZoneId[]) {
        if (!html.includes(`${zId}/`)) continue;
        const zRes = await fetch(`assets/layers/${zId}/`);
        if (!zRes.ok) continue;
        const zHtml = await zRes.text();

        const pickFile = (stem: string): string | null => {
          if (zHtml.includes(`${stem}.png`)) return `${stem}.png`;
          if (zHtml.includes(`${stem}.webp`)) return `${stem}.webp`;
          return null;
        };

        const farFile = pickFile('00_far');
        if (!farFile) continue;

        const layerSet: ZoneLayerSet = { hasCustomLayers: true };
        this.customLayers.set(zId, layerSet);

        const loadLayer = (stem: string, assign: (t: THREE.Texture) => void) => {
          const fname = pickFile(stem);
          if (!fname) return;
          loader.load(`assets/layers/${zId}/${fname}`, (t) => {
            t.colorSpace = THREE.SRGBColorSpace;
            t.wrapS = THREE.ClampToEdgeWrapping;
            t.wrapT = THREE.ClampToEdgeWrapping;
            t.anisotropy = 4;
            assign(t);
            if (this.activeZoneId === zId) this.applyZoneMaterials(zId);
          });
        };

        loadLayer('00_far', (t) => {
          layerSet.far = t;
        });
        loadLayer('01_mid', (t) => {
          layerSet.mid = t;
        });
        loadLayer('02_walk', (t) => {
          layerSet.walk = t;
        });
        loadLayer('03_front_occluders', (t) => {
          layerSet.occluders = t;
        });
        loadLayer('04_fg', (t) => {
          layerSet.fg = t;
        });

        if (zHtml.includes('manifest.json')) {
          try {
            const mRes = await fetch(`assets/layers/${zId}/manifest.json`);
            if (mRes.ok) {
              layerSet.manifest = (await mRes.json()) as LayerManifest;
            }
          } catch {
            // Optional manifest ignored if invalid
          }
        }
        if (this.activeZoneId === zId) this.applyZoneMaterials(zId);
      }
    } catch {
      // Directory listing unavailable -> fallback relief stage remains active
    }
  }

  private rebuildShadowCatcher(zoneId: DioramaZoneId): void {
    const spec: DioramaZoneSpec = DIORAMA_ZONES[zoneId];
    const u0 = spec.walkSpan[0];
    const u1 = spec.walkSpan[1];
    const steps = 40;
    const positions: number[] = [];
    const normals: number[] = [];
    const indices: number[] = [];

    for (let i = 0; i <= steps; i++) {
      const u = THREE.MathUtils.lerp(u0, u1, i / steps);
      const fp = sampleFloorPoint(spec, u);
      const x = uToWorldX(u);
      const y = fp.y + 0.015;
      positions.push(x, y, CHARACTER_PLANE_Z + 0.65, x, y, CHARACTER_PLANE_Z - 0.65);
      normals.push(0, 1, 0, 0, 1, 0);
      if (i < steps) {
        const b = i * 2;
        indices.push(b, b + 2, b + 1, b + 1, b + 2, b + 3);
      }
    }

    const oldGeo = this.shadowCatcherMesh.geometry;
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
    geo.setAttribute('normal', new THREE.Float32BufferAttribute(normals, 3));
    geo.setIndex(indices);
    this.shadowCatcherMesh.geometry = geo;
    oldGeo.dispose();
  }

  private applyZoneMaterials(zoneId: DioramaZoneId): void {
    const spec = DIORAMA_ZONES[zoneId];
    const relief = this.reliefBundles.get(zoneId);
    const layers = this.customLayers.get(zoneId);

    const usingCustom = Boolean(layers?.hasCustomLayers && layers.far);
    this.multiGroup.visible = usingCustom;
    this.reliefGroup.visible = !usingCustom;

    if (usingCustom && layers) {
      const m = layers.manifest;
      const ov = m?.overscan ?? 1.08;
      this.applyLayerDepth(this.farMesh, m?.zFar ?? -18.0, ov + 0.04);
      this.applyLayerDepth(this.midMesh, m?.zMid ?? -7.5, ov + 0.02);
      this.applyLayerDepth(this.walkMesh, m?.zWalk ?? -0.25, ov);
      this.applyLayerDepth(this.occluderMesh, m?.zOccluders ?? 1.15, ov);
      this.applyLayerDepth(this.layerFgMesh, m?.zFg ?? 2.45, ov);

      this.farMat.uniforms.uMap.value = layers.far ?? relief?.albedo ?? this.fallbackAlbedo;
      this.midMat.uniforms.uMap.value = layers.mid ?? this.fallbackTransparent;
      this.walkMat.uniforms.uMap.value = layers.walk ?? this.fallbackTransparent;
      this.occluderMat.uniforms.uMap.value = layers.occluders ?? this.fallbackTransparent;
      this.midMesh.visible = Boolean(layers.mid);
      this.walkMesh.visible = Boolean(layers.walk);
      this.occluderMesh.visible = Boolean(layers.occluders);
      this.layerFgMesh.visible = Boolean(layers.fg);
      if (layers.fg) {
        this.layerFgMat.uniforms.uMap.value = layers.fg;
      }

      for (const mat of [this.farMat, this.midMat, this.walkMat, this.occluderMat]) {
        mat.uniforms.uAmbientColor.value.set(spec.ambientColor);
        mat.uniforms.uAmbientIntensity.value = spec.ambientIntensity;
        mat.uniforms.uWaterRect.value.set(...spec.waterRect);
      }
      return;
    }

    if (relief) {
      this.reliefMat.uniforms.uAlbedo.value = relief.albedo;
      this.reliefMat.uniforms.uDepth.value = relief.depth;
      this.reliefMat.uniforms.uNormal.value = relief.normal;
      this.reliefMat.uniforms.uAmbientColor.value.set(spec.ambientColor);
      this.reliefMat.uniforms.uAmbientIntensity.value = spec.ambientIntensity;
      this.reliefMat.uniforms.uWaterRect.value.set(...spec.waterRect);

      if (spec.fgPath && relief.fg) {
        this.reliefFgMesh.visible = true;
        this.reliefFgMat.uniforms.uMap.value = relief.fg;
        if (spec.fgAnchor === 'bottom') {
          this.reliefFgMesh.scale.set(1.25, 0.92, 1);
          this.reliefFgMesh.position.set(5.4, -4.45, 2.35);
        } else {
          this.reliefFgMesh.scale.set(0.92, 0.92, 1);
          this.reliefFgMesh.position.set(-7.9, -4.2, 2.35);
        }
      } else {
        this.reliefFgMesh.visible = false;
      }
    }
  }

  public setActiveZone(zoneId: DioramaZoneId): void {
    this.activeZoneId = zoneId;
    this.rebuildShadowCatcher(zoneId);
    this.applyZoneMaterials(zoneId);
  }

  public isMultiLayerActive(): boolean {
    const layers = this.customLayers.get(this.activeZoneId);
    return Boolean(layers?.hasCustomLayers && layers.far);
  }

  public getActiveLayerCount(): number {
    const layers = this.customLayers.get(this.activeZoneId);
    if (!layers?.hasCustomLayers || !layers.far) return 0;
    let count = 1;
    if (layers.mid) count++;
    if (layers.walk) count++;
    if (layers.occluders) count++;
    if (layers.fg) count++;
    return count;
  }

  public update(
    elapsed: number,
    lights: DynamicLight3D[],
    waterRect: [number, number, number, number],
    waterTint: number,
    waterShimmer: number,
    flashback: number,
    possession: number,
  ): void {
    for (let i = 0; i < MAX_LIGHTS; i++) {
      const dl = lights[i];
      if (dl) {
        this.lightPosArr[i].copy(dl.position);
        this.lightColArr[i].copy(dl.color as THREE.Color).multiplyScalar(dl.intensity);
        this.lightRadArr[i] = dl.radius;
      } else {
        this.lightRadArr[i] = 0;
      }
    }

    const targets = this.isMultiLayerActive()
      ? [this.farMat, this.midMat, this.walkMat, this.occluderMat]
      : [this.reliefMat];

    for (const mat of targets) {
      mat.uniforms.uTime.value = elapsed;
      mat.uniforms.uWaterRect.value.set(...waterRect);
      mat.uniforms.uWaterTint.value.setHex(waterTint);
      mat.uniforms.uWaterShimmer.value = waterShimmer;
      mat.uniforms.uFlashback.value = flashback;
      mat.uniforms.uPossession.value = possession;
    }
  }

  public dispose(): void {
    this.shadowCatcherMesh.geometry.dispose();
    for (const d of this.disposables) d.dispose();
  }
}
