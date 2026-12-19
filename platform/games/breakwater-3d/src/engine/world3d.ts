import * as THREE from 'three';
import {
  createBackdropRidgeTexture,
  createBasaltRockMaps,
  createCobbleMaps,
  createConcreteMaps,
  createDockPlankMaps,
  createPainterlyMaterial,
  createPineFoliageTexture,
  createRadialSpriteTexture,
  createSignboardTexture,
  createTapeConsoleTexture,
  createWetSandMaps,
} from './textures.js';

export type SurfaceKind = 'wood' | 'sand' | 'gravel' | 'cave_stone' | 'cobble';
export type ZoneId =
  | 'ferry_cove'
  | 'bonfire_beach'
  | 'pine_trail'
  | 'sea_caves'
  | 'viaduct_bunker';

export interface TerrainSample {
  x: number;
  y: number;
  z: number;
  slope: number;
  surface: SurfaceKind;
  zone: ZoneId;
  camTargetY: number;
  camDist: number;
  fogDensity: number;
}

export interface Interactable3D {
  id: string;
  label: string;
  actionHint: string;
  worldPos: THREE.Vector3;
  radius: number;
  zone: ZoneId;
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

const SkyVertexShader = /* glsl */ `
  varying vec2 vUv;
  void main() {
    vUv = uv;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }
`;

const SkyFragmentShader = /* glsl */ `
  uniform float uTime;
  uniform float uFlashback;
  uniform float uPossession;
  varying vec2 vUv;

  float hash21(vec2 p) {
    p = fract(p * vec2(234.34, 435.345));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
  }

  float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
  }

  void main() {
    vec3 zenith = vec3(0.025, 0.065, 0.11);
    vec3 midSky = vec3(0.08, 0.19, 0.25);
    vec3 horizon = vec3(0.18, 0.34, 0.40);
    vec3 col = mix(horizon, midSky, smoothstep(0.04, 0.46, vUv.y));
    col = mix(col, zenith, smoothstep(0.46, 0.96, vUv.y));

    // Layered drifting twilight cloud wisps
    vec2 cloudUv = vec2(vUv.x * 7.5 + uTime * 0.008, vUv.y * 4.2);
    float c = noise(cloudUv) * 0.65 + noise(cloudUv * 2.3 - vec2(uTime * 0.012, 0.0)) * 0.35;
    float cloudMask = smoothstep(0.54, 0.85, c) * smoothstep(0.18, 0.72, vUv.y) * smoothstep(0.96, 0.65, vUv.y);
    col = mix(col, vec3(0.22, 0.39, 0.46), cloudMask * 0.36);

    // Subtle crisp starfield in upper indigo dusk sky
    vec2 starCell = floor(vUv * vec2(260.0, 100.0));
    float starRnd = hash21(starCell);
    if (starRnd > 0.992 && vUv.y > 0.42) {
      float twinkle = 0.55 + 0.45 * sin(uTime * 2.4 + starRnd * 50.0);
      col += vec3(0.75, 0.88, 0.96) * twinkle * smoothstep(0.42, 0.78, vUv.y) * 0.8;
    }

    if (uFlashback > 0.01) {
      col = mix(col, vec3(0.56, 0.39, 0.20) + vUv.y * vec3(-0.1, -0.05, 0.02), uFlashback * 0.85);
    }
    if (uPossession > 0.01) {
      col = mix(col, vec3(0.28, 0.05, 0.06), uPossession * 0.82);
    }

    gl_FragColor = vec4(col, 1.0);
  }
`;

const OceanVertexShader = /* glsl */ `
  uniform float uTime;
  varying vec3 vWorldPos;
  varying vec3 vNormal;

  void main() {
    vec4 wp = modelMatrix * vec4(position, 1.0);
    float w1 = sin(wp.x * 0.42 + uTime * 1.45) * 0.075;
    float w2 = cos(wp.z * 0.56 - uTime * 1.15) * 0.055;
    wp.y += w1 + w2;
    vWorldPos = wp.xyz;
    float dx = cos(wp.x * 0.42 + uTime * 1.45) * 0.42 * 0.075;
    float dz = -sin(wp.z * 0.56 - uTime * 1.15) * 0.56 * 0.055;
    vNormal = normalize(vec3(-dx, 1.0, -dz));
    gl_Position = projectionMatrix * viewMatrix * wp;
  }
`;

const OceanFragmentShader = /* glsl */ `
  uniform float uTime;
  uniform float uBeamAngle;
  uniform float uFlashback;
  uniform float uPossession;
  varying vec3 vWorldPos;
  varying vec3 vNormal;

  void main() {
    vec3 viewDir = normalize(cameraPosition - vWorldPos);
    float fresnel = pow(1.0 - max(0.0, dot(viewDir, vNormal)), 3.2);

    vec3 deepWater = vec3(0.025, 0.075, 0.115);
    vec3 twilightSky = vec3(0.085, 0.21, 0.27);
    vec3 col = mix(deepWater, twilightSky, fresnel * 0.65);

    vec3 moonDir = normalize(vec3(-0.35, 0.42, -0.84));
    vec3 halfVec = normalize(moonDir + viewDir);
    float moonSpec = pow(max(0.0, dot(vNormal, halfVec)), 64.0);
    col += vec3(0.58, 0.78, 0.88) * moonSpec * 0.75;

    // Distant rotating golden lighthouse sweep across the water waves
    vec2 toFrag = vWorldPos.xz - vec2(-46.0, -34.0);
    float distLH = length(toFrag);
    vec2 beamDir = vec2(cos(uBeamAngle), sin(uBeamAngle));
    float align = dot(normalize(toFrag + 0.0001), beamDir);
    float sweep = smoothstep(0.955, 0.996, align) * exp(-distLH * 0.02);
    col += vec3(1.0, 0.84, 0.42) * sweep * (0.36 + 0.48 * fresnel);

    // Subtle shoreline ripple shimmer near cove (z > -4.0)
    float shore = smoothstep(-7.5, -1.6, vWorldPos.z) * smoothstep(2.0, -2.5, vWorldPos.z);
    float foam = smoothstep(0.55, 0.92, sin(vWorldPos.z * 3.8 + uTime * 2.1 + sin(vWorldPos.x * 0.6)));
    col += vec3(0.24, 0.42, 0.48) * shore * foam * 0.28;

    if (uFlashback > 0.01) {
      col = mix(col, col * vec3(1.4, 1.1, 0.72) + vec3(0.09, 0.055, 0.015), uFlashback);
    }
    if (uPossession > 0.01) {
      col = mix(col, col * vec3(1.45, 0.34, 0.28), uPossession);
    }

    gl_FragColor = vec4(col, 0.95);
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
      // Smooth longitudinal fade cleanly dissolving to zero at far edge (zero blunt cap)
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
      // Jagged lightning/waveform fracture down center axis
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

      // Concentric swirling spectral ripples inside dark-jade center so rings stay crisp under bloom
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

const CavePoolShader = {
  vertexShader: /* glsl */ `
    varying vec2 vUv;
    void main() {
      vUv = uv;
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }
  `,
  fragmentShader: /* glsl */ `
    uniform float uTime;
    uniform vec3 uRiftColor;
    uniform float uRiftStrength;
    varying vec2 vUv;

    void main() {
      vec2 p = vUv * 2.0 - 1.0;
      float angle = atan(p.y, p.x);
      float organicEdge = sin(angle * 4.0 + 0.8) * 0.09 + cos(angle * 7.0 - 0.5) * 0.05;
      float r = length(p) + organicEdge;
      float alpha = smoothstep(0.95, 0.34, r);

      float wave = sin(p.x * 16.0 + uTime * 2.2) * cos(p.y * 14.0 - uTime * 1.7);
      vec3 basePool = vec3(0.04, 0.14, 0.19) + vec3(0.02, 0.06, 0.08) * wave;
      float centerRef = smoothstep(0.68, 0.05, r) * (0.65 + 0.35 * wave);
      vec3 col = basePool + uRiftColor * centerRef * uRiftStrength;
      gl_FragColor = vec4(col, alpha * 0.86);
    }
  `,
};

const LoopCurtainShader = {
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
      float horiz = smoothstep(1.0, 0.15, abs(p.x));
      float vert = smoothstep(1.0, 0.1, abs(p.y));
      float scan = smoothstep(0.35, 0.95, sin(vUv.y * 65.0 - uTime * 11.0 + sin(vUv.x * 8.0) * 2.0));
      float wobble = 0.5 + 0.5 * sin(vUv.y * 18.0 + uTime * 4.5);

      vec3 tealShift = mix(vec3(0.14, 0.92, 0.78), vec3(0.38, 1.0, 0.65), uLocked);
      vec3 chromTint = mix(vec3(0.18, 0.75, 0.92), vec3(0.95, 0.32, 0.45), wobble * (1.0 - uLocked));
      vec3 col = mix(tealShift, chromTint, 0.35) * (0.45 + 0.85 * scan);
      float alpha = horiz * vert * (0.14 + 0.24 * scan);
      gl_FragColor = vec4(col, alpha);
    }
  `,
};

export function sampleWorldTerrain(x: number): TerrainSample {
  const cx = THREE.MathUtils.clamp(x, -24, 88);

  if (cx < -2) {
    // Zone 1: Ferry Cove timber pier
    return {
      x: cx,
      y: 1.45,
      z: Math.sin(cx * 0.09) * 0.22,
      slope: 0,
      surface: 'wood',
      zone: 'ferry_cove',
      camTargetY: 1.35,
      camDist: 10.8,
      fogDensity: 0.0082,
    };
  }
  if (cx < 20) {
    // Zone 2: Smooth angled timber ramp (-2..+4) down onto wet driftwood beach & bonfire
    const rampT = Math.max(0, Math.min(1, (cx + 2) / 6.0));
    const sRamp = rampT * rampT * (3 - 2 * rampT);
    const baseY =
      THREE.MathUtils.lerp(1.45, 0.42, sRamp) + Math.sin(Math.max(0, cx - 4) * 0.22) * 0.08;
    return {
      x: cx,
      y: baseY,
      z: Math.sin(cx * 0.14) * 0.6,
      slope: rampT < 1 ? -0.17 : 0.02,
      surface: cx < 2.2 ? 'wood' : 'sand',
      zone: 'bonfire_beach',
      camTargetY: 1.35,
      camDist: 10.6,
      fogDensity: 0.0085,
    };
  }
  if (cx < 44) {
    // Zone 3: Pine Cliff switchback trail climbing past Pacific Northwest conifers
    const t = (cx - 20) / 24;
    const smoothT = t * t * (3 - 2 * t);
    const y = THREE.MathUtils.lerp(0.45, 3.85, smoothT) + Math.sin(t * Math.PI * 3) * 0.12;
    const z = Math.sin(t * Math.PI * 2) * 1.2;
    return {
      x: cx,
      y,
      z,
      slope: 0.14,
      surface: 'gravel',
      zone: 'pine_trail',
      camTargetY: 1.4,
      camDist: 11.4,
      fogDensity: 0.0095,
    };
  }
  if (cx < 66) {
    // Zone 4: Sea Caves vaulted basalt cavern & volumetric rift pool
    const t = (cx - 44) / 22;
    const dip = Math.sin(t * Math.PI);
    const y = THREE.MathUtils.lerp(3.85, 2.25, t) - dip * 0.85;
    const z = -Math.sin(t * Math.PI) * 1.0;
    return {
      x: cx,
      y,
      z,
      slope: -0.06,
      surface: 'cave_stone',
      zone: 'sea_caves',
      camTargetY: 1.5,
      camDist: 11.0,
      fogDensity: 0.013,
    };
  }
  // Zone 5: Relay Viaduct stone bridge & Coastal Signal Bunker
  const t = (cx - 66) / 22;
  const y = THREE.MathUtils.lerp(2.25, 3.15, Math.min(1, t * 1.4));
  return {
    x: cx,
    y,
    z: Math.sin(t * Math.PI) * 0.35,
    slope: t < 0.7 ? 0.06 : 0,
    surface: 'cobble',
    zone: 'viaduct_bunker',
    camTargetY: 1.5,
    camDist: 11.6,
    fogDensity: 0.009,
  };
}

/**
 * One Continuous Seamless 3D Coastal Island (`x = -24 .. +88` meters)
 * with painterly Pacific Northwest ridges, volumetric shaders, recessed bunker interior,
 * detailed 1947 analog tape deck, and real-time PCFSoftShadowMap lighting.
 */
export class World3D {
  public readonly scene = new THREE.Scene();
  public readonly walkableMeshes: THREE.Object3D[] = [];
  public readonly interactables: Interactable3D[] = [];

  private sunLight: THREE.DirectionalLight;
  private hemiLight: THREE.HemisphereLight;
  private skyMat: THREE.ShaderMaterial;
  private oceanMat: THREE.ShaderMaterial;
  private mistBands: Array<{ mesh: THREE.Mesh; speed: number; baseX: number }> = [];
  private lighthousePivot = new THREE.Group();
  private pierLampLight: THREE.PointLight;
  private bonfireLight: THREE.PointLight;
  private bonfireGroup = new THREE.Group();
  private emberPoints: THREE.Points;
  private emberSeeds: Array<{ speed: number; phase: number; radius: number }> = [];
  private fireflyPoints: THREE.Points;
  private fireflySeeds: Array<{ baseX: number; baseY: number; baseZ: number; phase: number }> = [];
  private skipStone: THREE.Mesh;
  private skipRipples: THREE.Mesh[] = [];
  private skipTimer = -1;
  private pineTrees: Array<{ group: THREE.Group; phase: number }> = [];

  // 3-Stage Volumetric Sea Caves Rift + Feathered Pool
  private riftStage: 0 | 1 | 2 | 3 | 4 = 1;
  private riftGroup = new THREE.Group();
  private riftYellowTri: THREE.LineLoop;
  private riftYellowHalo: THREE.Sprite;
  private riftCrimsonCrack: THREE.Mesh;
  private riftCrimsonMat: THREE.ShaderMaterial;
  private riftEmeraldPlane: THREE.Mesh;
  private riftEmeraldMat: THREE.ShaderMaterial;
  private riftCornerTris: THREE.LineLoop[] = [];
  private riftLight: THREE.PointLight;
  private cavePoolMat: THREE.ShaderMaterial;

  // Viaduct VHS Loop Curtain & Bunker Recessed Room
  private loopCurtain: THREE.Mesh;
  private loopCurtainMat: THREE.ShaderMaterial;
  private bunkerDoorPivot = new THREE.Group();
  private bunkerSpillLight: THREE.PointLight;
  private bunkerSpillBeam: THREE.Mesh;
  private bunkerDoorOpen = false;
  private bunkerDoorAngle = 0;
  private towerBeaconLight: THREE.PointLight;
  private towerBeaconMat: THREE.MeshBasicMaterial;
  private tapeReelL: THREE.Group;
  private tapeReelR: THREE.Group;
  private hoverHalo: THREE.Mesh;
  private hoveredId: string | null = null;
  private bonfireLit = true;
  private loopAnomalyActive = true;
  private spriteTex: THREE.Texture;

  private disposables: Array<{ dispose: () => void }> = [];

  constructor() {
    this.scene.background = new THREE.Color(0x09161e);
    this.scene.fog = new THREE.FogExp2(0x0f222c, 0.0082);

    this.hemiLight = new THREE.HemisphereLight(0x78b2cc, 0x1d2e36, 1.48);
    this.scene.add(this.hemiLight);

    this.sunLight = new THREE.DirectionalLight(0xc2e6f5, 2.05);
    this.sunLight.position.set(-10, 22, 14);
    this.sunLight.castShadow = true;
    this.sunLight.shadow.mapSize.set(2048, 2048);
    this.sunLight.shadow.camera.near = 2;
    this.sunLight.shadow.camera.far = 75;
    this.sunLight.shadow.camera.left = -22;
    this.sunLight.shadow.camera.right = 22;
    this.sunLight.shadow.camera.top = 18;
    this.sunLight.shadow.camera.bottom = -14;
    this.sunLight.shadow.bias = -0.0005;
    this.scene.add(this.sunLight);
    this.scene.add(this.sunLight.target);

    this.spriteTex = createRadialSpriteTexture();
    this.disposables.push(this.spriteTex);

    // Custom GLSL Twilight Sky Dome (`z = -74`) with clouds, twinkling stars & dusk gradient
    this.skyMat = new THREE.ShaderMaterial({
      uniforms: {
        uTime: { value: 0 },
        uFlashback: { value: 0 },
        uPossession: { value: 0 },
      },
      vertexShader: SkyVertexShader,
      fragmentShader: SkyFragmentShader,
      depthWrite: false,
    });
    const skyGeo = new THREE.PlaneGeometry(340, 125);
    const skyPlane = new THREE.Mesh(skyGeo, this.skyMat);
    skyPlane.position.set(32, 26, -74);
    this.scene.add(skyPlane);
    this.disposables.push(this.skyMat, skyGeo);

    // Pale glowing crescent moon + soft radial halo
    const moonMesh = new THREE.Mesh(
      new THREE.CircleGeometry(2.1, 28),
      new THREE.MeshBasicMaterial({ color: 0xebf6fb }),
    );
    moonMesh.position.set(5, 22, -68);
    this.scene.add(moonMesh);

    const moonHalo = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.spriteTex,
        color: 0x8ad0e6,
        transparent: true,
        opacity: 0.42,
        blending: THREE.AdditiveBlending,
      }),
    );
    moonHalo.scale.set(16, 16, 1);
    moonHalo.position.set(5, 22, -68.2);
    this.scene.add(moonHalo);

    // 3 Multi-Layer Painted Pacific Northwest Mountain & Douglas-Fir Ridge Silhouettes
    const layerDepths = [-52, -39, -27];
    const layerHeights = [24, 21, 18];
    const layerColors = [0x92b8c6, 0x769fab, 0x5c828e];
    ([0, 1, 2] as const).forEach((idx) => {
      const tex = createBackdropRidgeTexture(idx);
      tex.repeat.set(2.2, 1);
      const rGeo = new THREE.PlaneGeometry(250, layerHeights[idx]);
      const rMat = new THREE.MeshBasicMaterial({
        map: tex,
        color: layerColors[idx],
        transparent: true,
        alphaTest: 0.08,
        depthWrite: false,
      });
      const ridgeMesh = new THREE.Mesh(rGeo, rMat);
      ridgeMesh.position.set(32, layerHeights[idx] * 0.42 - 1.2, layerDepths[idx]);
      this.scene.add(ridgeMesh);
      this.disposables.push(tex, rGeo, rMat);
    });

    // Translucent drifting coastal mist bands across ocean & coves
    for (let m = 0; m < 6; m++) {
      const mistMat = new THREE.SpriteMaterial({
        map: this.spriteTex,
        color: 0x6ea6b8,
        transparent: true,
        opacity: 0.12,
        depthWrite: false,
      });
      const mist = new THREE.Mesh(
        new THREE.PlaneGeometry(28, 5.5),
        new THREE.MeshBasicMaterial({
          map: this.spriteTex,
          color: 0x8cc2d4,
          transparent: true,
          opacity: 0.14,
          depthWrite: false,
        }),
      );
      const bx = -20 + m * 22;
      mist.position.set(bx, 1.9 + (m % 2) * 0.9, -15 - (m % 3) * 4);
      this.scene.add(mist);
      this.mistBands.push({ mesh: mist, speed: 0.35 + (m % 3) * 0.12, baseX: bx });
      mistMat.dispose();
    }

    // Custom GLSL Reflective Twilight Ocean (`y = 0`)
    const oceanGeo = new THREE.PlaneGeometry(220, 96, 96, 42);
    oceanGeo.rotateX(-Math.PI / 2);
    this.oceanMat = new THREE.ShaderMaterial({
      uniforms: {
        uTime: { value: 0 },
        uBeamAngle: { value: 0.35 },
        uFlashback: { value: 0 },
        uPossession: { value: 0 },
      },
      vertexShader: OceanVertexShader,
      fragmentShader: OceanFragmentShader,
      transparent: true,
    });
    const oceanMesh = new THREE.Mesh(oceanGeo, this.oceanMat);
    oceanMesh.position.set(32, 0, -28);
    this.scene.add(oceanMesh);
    this.disposables.push(oceanGeo, this.oceanMat);

    // Painterly Gouache Materials
    const woodMaps = createDockPlankMaps(10, 1);
    const sandMaps = createWetSandMaps(8, 2);
    const basaltMaps = createBasaltRockMaps(1, 1);
    const cobbleMaps = createCobbleMaps(8, 2);
    const concreteMaps = createConcreteMaps(2, 2);
    const pineTex = createPineFoliageTexture();

    const woodMat = createPainterlyMaterial({
      map: woodMaps.map,
      bumpMap: woodMaps.bumpMap,
      bumpScale: 0.05,
      roughness: 0.88,
      rimColor: 0x6ea6bc,
    });
    const sandMat = createPainterlyMaterial({
      map: sandMaps.map,
      bumpMap: sandMaps.bumpMap,
      bumpScale: 0.04,
      roughness: 0.82,
      rimColor: 0x5c8fa4,
    });
    const rockMat = createPainterlyMaterial({
      map: basaltMaps.map,
      bumpMap: basaltMaps.bumpMap,
      bumpScale: 0.08,
      roughness: 0.92,
      rimColor: 0x5e9cb2,
    });
    const cobbleMat = createPainterlyMaterial({
      map: cobbleMaps.map,
      bumpMap: cobbleMaps.bumpMap,
      bumpScale: 0.06,
      roughness: 0.86,
      rimColor: 0x7ab4cb,
    });
    const concreteMat = createPainterlyMaterial({
      map: concreteMaps.map,
      bumpMap: concreteMaps.bumpMap,
      bumpScale: 0.05,
      roughness: 0.88,
      rimColor: 0x8eb8c4,
    });
    const pineMat = createPainterlyMaterial({
      map: pineTex,
      roughness: 0.9,
      rimColor: 0x4b8778,
      rimStrength: 0.25,
    });
    const ironMat = createPainterlyMaterial({ color: 0x354047, metalness: 0.18, roughness: 0.62 });

    // Seamless continuous walkable terrain ribbons (`x = -24 .. +88`)
    this.buildWalkableSegment(-24, -1.8, 4.6, woodMat, true);
    this.buildWalkableSegment(-2.0, 2.4, 4.6, woodMat, true);
    this.buildWalkableSegment(2.0, 20.2, 5.8, sandMat, true);
    this.buildWalkableSegment(20, 44.2, 5.4, rockMat, true);
    this.buildWalkableSegment(44, 66.2, 5.4, rockMat, true);
    this.buildWalkableSegment(66, 88, 5.0, cobbleMat, true);

    // ZONE 1: Ferry Cove Pier & Soft Volumetric Lighthouse Sweep
    this.pierLampLight = this.buildFerryCoveZone(woodMat, ironMat, rockMat);

    // ZONE 2: Driftwood Beach, Campfire & Radial-Sprite Embers
    const bfx = 9.5;
    const bfs = sampleWorldTerrain(bfx);
    this.bonfireGroup.position.set(bfx, bfs.y, bfs.z - 0.55);
    this.scene.add(this.bonfireGroup);
    this.bonfireLight = new THREE.PointLight(0xff8e3c, 6.2, 18, 1.7);
    this.bonfireLight.position.set(0, 0.9, 0);
    this.bonfireLight.castShadow = true;
    this.bonfireGroup.add(this.bonfireLight);
    this.emberPoints = this.buildBonfireAndBeachZone(woodMat, rockMat);

    this.skipStone = new THREE.Mesh(
      new THREE.SphereGeometry(0.11, 8, 6),
      createPainterlyMaterial({ color: 0x8ea0a4, roughness: 0.7 }),
    );
    this.skipStone.scale.set(1.2, 0.45, 1.1);
    this.skipStone.visible = false;
    this.scene.add(this.skipStone);

    const ripMat = new THREE.MeshBasicMaterial({
      color: 0x9ad8e8,
      transparent: true,
      opacity: 0,
      side: THREE.DoubleSide,
    });
    for (let i = 0; i < 4; i++) {
      const rGeo = new THREE.RingGeometry(0.22, 0.3, 24);
      rGeo.rotateX(-Math.PI / 2);
      const rMesh = new THREE.Mesh(rGeo, ripMat.clone());
      rMesh.position.y = 0.06;
      rMesh.visible = false;
      this.scene.add(rMesh);
      this.skipRipples.push(rMesh);
    }

    // ZONE 3: Pine Cliff Switchback Trail, Visible Painted Signpost & Layered Conifers
    this.buildPineTrailZone(rockMat, woodMat, pineMat, ironMat);

    // ZONE 4: Sea Caves Cavern, Feathered Rocky Tidal Pool & Volumetric 3-Stage Rift
    const riftInit = this.buildSeaCavesZone(rockMat);
    this.riftYellowTri = riftInit.yellowTri;
    this.riftYellowHalo = riftInit.yellowHalo;
    this.riftCrimsonCrack = riftInit.crimsonCrack;
    this.riftCrimsonMat = riftInit.crimsonMat;
    this.riftEmeraldPlane = riftInit.emeraldPlane;
    this.riftEmeraldMat = riftInit.emeraldMat;
    this.riftCornerTris = riftInit.cornerTris;
    this.riftLight = riftInit.riftLight;
    this.cavePoolMat = riftInit.cavePoolMat;

    // ZONE 5: Relay Viaduct Chronal Curtain, Recessed Warm Bunker Interior & 1947 Tape Rack
    const z5 = this.buildViaductAndBunkerZone(cobbleMat, concreteMat, ironMat);
    this.loopCurtain = z5.loopCurtain;
    this.loopCurtainMat = z5.loopCurtainMat;
    this.bunkerSpillLight = z5.bunkerSpillLight;
    this.bunkerSpillBeam = z5.bunkerSpillBeam;
    this.towerBeaconLight = z5.towerBeaconLight;
    this.towerBeaconMat = z5.towerBeaconMat;
    this.tapeReelL = z5.tapeReelL;
    this.tapeReelR = z5.tapeReelR;

    // Ambient coastal fireflies / rift motes using soft radial sprite
    this.fireflyPoints = this.buildAmbientFireflies();

    // Hover highlight ring floating smoothly onto focused Interactable3D
    const hGeo = new THREE.RingGeometry(0.55, 0.68, 28);
    hGeo.rotateX(-Math.PI / 2);
    const hMat = new THREE.MeshBasicMaterial({
      color: 0x38f2c8,
      transparent: true,
      opacity: 0,
      side: THREE.DoubleSide,
    });
    this.hoverHalo = new THREE.Mesh(hGeo, hMat);
    this.scene.add(this.hoverHalo);

    this.registerInteractables();
    this.setRiftStage(1);
  }

  private buildWalkableSegment(
    x0: number,
    x1: number,
    widthZ: number,
    mat: THREE.Material,
    registerWalkable: boolean,
  ): void {
    const steps = Math.max(8, Math.round((x1 - x0) / 0.45));
    const positions: number[] = [];
    const normals: number[] = [];
    const uvs: number[] = [];
    const indices: number[] = [];

    for (let i = 0; i <= steps; i++) {
      const t = i / steps;
      const x = THREE.MathUtils.lerp(x0, x1, t);
      const p = sampleWorldTerrain(x);
      const half = widthZ * 0.5;
      positions.push(x, p.y, p.z + half, x, p.y, p.z - half);
      normals.push(0, 1, 0, 0, 1, 0);
      uvs.push(x * 0.16, 0, x * 0.16, 1);

      if (i < steps) {
        const b = i * 2;
        indices.push(b, b + 2, b + 1, b + 1, b + 2, b + 3);
      }
    }

    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
    geo.setAttribute('normal', new THREE.Float32BufferAttribute(normals, 3));
    geo.setAttribute('uv', new THREE.Float32BufferAttribute(uvs, 2));
    geo.setIndex(indices);
    geo.computeVertexNormals();

    const mesh = new THREE.Mesh(geo, mat);
    mesh.receiveShadow = true;
    mesh.castShadow = true;
    mesh.name = `walk_${x0}_${x1}`;
    this.scene.add(mesh);
    if (registerWalkable) {
      this.walkableMeshes.push(mesh);
    }
    this.disposables.push(geo);

    const skirtPos: number[] = [];
    const skirtIdx: number[] = [];
    for (let i = 0; i <= steps; i++) {
      const t = i / steps;
      const x = THREE.MathUtils.lerp(x0, x1, t);
      const p = sampleWorldTerrain(x);
      const zFront = p.z + widthZ * 0.5;
      skirtPos.push(x, p.y, zFront, x, -1.2, zFront + 0.55);
      if (i < steps) {
        const b = i * 2;
        skirtIdx.push(b, b + 1, b + 2, b + 1, b + 3, b + 2);
      }
    }
    const sGeo = new THREE.BufferGeometry();
    sGeo.setAttribute('position', new THREE.Float32BufferAttribute(skirtPos, 3));
    sGeo.setIndex(skirtIdx);
    sGeo.computeVertexNormals();
    const sMesh = new THREE.Mesh(sGeo, mat);
    sMesh.receiveShadow = true;
    this.scene.add(sMesh);
    this.disposables.push(sGeo);
  }

  private buildFerryCoveZone(
    woodMat: THREE.Material,
    ironMat: THREE.Material,
    rockMat: THREE.Material,
  ): THREE.PointLight {
    const postGeo = new THREE.CylinderGeometry(0.14, 0.16, 2.8, 8);
    for (let px = -22; px <= -2; px += 3.5) {
      const p = sampleWorldTerrain(px);
      for (const side of [-1.95, 1.95]) {
        const post = new THREE.Mesh(postGeo, woodMat);
        post.position.set(px, p.y - 0.55, p.z + side);
        post.castShadow = true;
        post.receiveShadow = true;
        this.scene.add(post);
      }
    }

    for (let px = -22; px < -3; px += 3.5) {
      const p = sampleWorldTerrain(px + 1.75);
      const rail = new THREE.Mesh(new THREE.BoxGeometry(3.55, 0.12, 0.12), woodMat);
      rail.position.set(px + 1.75, p.y + 0.72, p.z - 1.95);
      rail.castShadow = true;
      this.scene.add(rail);
    }

    // Shoreline basalt rocks seamlessly blending timber pier ramp (`x = -2..+4`) onto beach sand
    for (let rx = -1.5; rx <= 4.5; rx += 1.4) {
      const rp = sampleWorldTerrain(rx);
      const boulder = new THREE.Mesh(new THREE.DodecahedronGeometry(0.45 + (Math.abs(rx) % 0.35), 1), rockMat);
      boulder.scale.set(1.3, 0.65, 1.1);
      boulder.position.set(rx, rp.y - 0.12, rp.z - 2.35);
      boulder.receiveShadow = true;
      this.scene.add(boulder);
    }

    // Iconic glowing pier lantern post (`x = -12`) with soft halo sprite + real shadow light
    const lp = sampleWorldTerrain(-12);
    const pole = new THREE.Mesh(new THREE.CylinderGeometry(0.08, 0.1, 3.2, 8), ironMat);
    pole.position.set(-12, lp.y + 1.6, lp.z - 1.7);
    pole.castShadow = true;
    this.scene.add(pole);

    const lanternGlass = new THREE.Mesh(
      new THREE.CylinderGeometry(0.18, 0.14, 0.34, 8),
      new THREE.MeshBasicMaterial({ color: 0xffd78e }),
    );
    lanternGlass.position.set(-12, lp.y + 3.1, lp.z - 1.25);
    this.scene.add(lanternGlass);

    const lanternHalo = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.spriteTex,
        color: 0xffc66d,
        transparent: true,
        opacity: 0.72,
        blending: THREE.AdditiveBlending,
      }),
    );
    lanternHalo.scale.set(2.2, 2.2, 1);
    lanternHalo.position.set(-12, lp.y + 3.1, lp.z - 1.25);
    this.scene.add(lanternHalo);

    const pierLight = new THREE.PointLight(0xffb85c, 5.5, 18, 1.7);
    pierLight.position.set(-12, lp.y + 3.05, lp.z - 1.25);
    pierLight.castShadow = true;
    this.scene.add(pierLight);

    // Distant sculpted 3D headland (`x = -46, z = -34`) + lighthouse + GLSL soft volumetric beam
    const headland = new THREE.Mesh(new THREE.DodecahedronGeometry(7.2, 1), rockMat);
    headland.scale.set(1.5, 0.75, 1.1);
    headland.position.set(-46, 2.2, -34);
    this.scene.add(headland);

    const tower = new THREE.Mesh(
      new THREE.CylinderGeometry(1.05, 1.65, 9.6, 12),
      createPainterlyMaterial({ color: 0xd8ddd8, roughness: 0.85, rimColor: 0xffd480 }),
    );
    tower.position.set(-46, 9.2, -34);
    this.scene.add(tower);

    const beaconRoom = new THREE.Mesh(
      new THREE.CylinderGeometry(0.95, 0.95, 1.1, 12),
      new THREE.MeshBasicMaterial({ color: 0xffea96 }),
    );
    beaconRoom.position.set(-46, 14.3, -34);
    this.scene.add(beaconRoom);

    const beaconGlow = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.spriteTex,
        color: 0xffe084,
        transparent: true,
        opacity: 0.85,
        blending: THREE.AdditiveBlending,
      }),
    );
    beaconGlow.scale.set(6.5, 6.5, 1);
    beaconGlow.position.set(-46, 14.3, -34);
    this.scene.add(beaconGlow);

    this.lighthousePivot.position.set(-46, 14.3, -34);
    this.scene.add(this.lighthousePivot);

    // Open-ended volumetric cone (tip at origin, dissolving completely to 0 at vUv.y = 1)
    const beamGeo = new THREE.CylinderGeometry(0.3, 4.4, 34, 24, 1, true);
    beamGeo.translate(0, -17, 0);
    beamGeo.rotateZ(Math.PI / 2);
    const beamMat = new THREE.ShaderMaterial({
      uniforms: {
        uTime: { value: 0 },
        uColor: { value: new THREE.Color(0xffdc82) },
        uOpacity: { value: 0.24 },
      },
      vertexShader: VolumetricBeamShader.vertexShader,
      fragmentShader: VolumetricBeamShader.fragmentShader,
      transparent: true,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const beamCone = new THREE.Mesh(beamGeo, beamMat);
    beamCone.rotation.z = -0.14;
    this.lighthousePivot.add(beamCone);
    this.disposables.push(beamGeo, beamMat);

    return pierLight;
  }

  private buildBonfireAndBeachZone(woodMat: THREE.Material, rockMat: THREE.Material): THREE.Points {
    for (let i = 0; i < 6; i++) {
      const log = new THREE.Mesh(new THREE.CylinderGeometry(0.08, 0.1, 1.15, 7), woodMat);
      const a = (i / 6) * Math.PI * 2;
      log.position.set(Math.cos(a) * 0.25, 0.14, Math.sin(a) * 0.25);
      log.rotation.z = 1.08;
      log.rotation.y = a;
      log.castShadow = true;
      this.bonfireGroup.add(log);
    }

    for (let i = 0; i < 9; i++) {
      const a = (i / 9) * Math.PI * 2;
      const st = new THREE.Mesh(new THREE.DodecahedronGeometry(0.16, 0), rockMat);
      st.position.set(Math.cos(a) * 0.65, 0.08, Math.sin(a) * 0.65);
      this.bonfireGroup.add(st);
    }

    const bench = new THREE.Mesh(new THREE.CylinderGeometry(0.22, 0.24, 2.4, 8), woodMat);
    bench.rotation.z = Math.PI / 2;
    bench.position.set(-1.3, 0.22, 1.35);
    bench.castShadow = true;
    this.bonfireGroup.add(bench);

    const benchRight = new THREE.Mesh(new THREE.CylinderGeometry(0.2, 0.22, 2.3, 8), woodMat);
    benchRight.rotation.z = Math.PI / 2;
    benchRight.position.set(1.9, 0.22, 1.25);
    benchRight.castShadow = true;
    this.bonfireGroup.add(benchRight);

    const flameColors = [0xff6a1a, 0xffaa33, 0xffe484];
    for (let f = 0; f < 3; f++) {
      const fMesh = new THREE.Mesh(
        new THREE.ConeGeometry(0.22 - f * 0.04, 0.72 - f * 0.14, 7),
        new THREE.MeshBasicMaterial({
          color: flameColors[f],
          transparent: true,
          opacity: 0.88,
          blending: THREE.AdditiveBlending,
        }),
      );
      fMesh.position.set((f - 1) * 0.09, 0.38, (f % 2 - 0.5) * 0.06);
      this.bonfireGroup.add(fMesh);
    }

    // Soft radial sprite ember particles (`THREE.Points`)
    const count = 24;
    const pos = new Float32Array(count * 3);
    for (let i = 0; i < count; i++) {
      this.emberSeeds.push({
        speed: 0.7 + Math.random() * 0.9,
        phase: Math.random() * 6.28,
        radius: 0.1 + Math.random() * 0.32,
      });
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
    const mat = new THREE.PointsMaterial({
      size: 0.26,
      map: this.spriteTex,
      color: 0xffa844,
      transparent: true,
      opacity: 0.88,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const pts = new THREE.Points(geo, mat);
    this.bonfireGroup.add(pts);
    this.disposables.push(geo, mat);
    return pts;
  }

  private buildPineTrailZone(
    rockMat: THREE.Material,
    woodMat: THREE.Material,
    pineMat: THREE.Material,
    ironMat: THREE.Material,
  ): void {
    // Mossy basalt cliff wall & roadside boulders cleanly behind pine grove (`x = 18..45`)
    for (let cx = 19; cx <= 45; cx += 4.2) {
      const p = sampleWorldTerrain(cx);
      const cliff = new THREE.Mesh(new THREE.DodecahedronGeometry(3.2 + (cx % 2.4), 1), rockMat);
      cliff.scale.set(1.35, 2.1, 0.9);
      cliff.position.set(cx, p.y + 3.2, p.z - 6.8);
      cliff.castShadow = true;
      cliff.receiveShadow = true;
      this.scene.add(cliff);

      const curb = new THREE.Mesh(new THREE.DodecahedronGeometry(0.5, 1), rockMat);
      curb.scale.set(1.4, 0.68, 0.95);
      curb.position.set(cx + 1.4, p.y + 0.16, p.z - 2.65);
      this.scene.add(curb);
    }

    // Visible Pine Trail Wooden Signpost cleanly on open trail crest (`x = 24.5`)
    const sp = sampleWorldTerrain(24.5);
    const sx = 24.5;
    const sz = sp.z - 0.85;
    const post = new THREE.Mesh(new THREE.CylinderGeometry(0.08, 0.11, 2.45, 7), woodMat);
    post.position.set(sx, sp.y + 1.22, sz);
    post.castShadow = true;
    this.scene.add(post);

    const texA = createSignboardTexture('← FERRY COVE', '#6e5739');
    const boardA = new THREE.Mesh(
      new THREE.BoxGeometry(1.35, 0.34, 0.08),
      createPainterlyMaterial({ map: texA, roughness: 0.85, rimColor: 0xffe4a0 }),
    );
    boardA.position.set(sx - 0.32, sp.y + 2.08, sz + 0.06);
    boardA.rotation.y = 0.18;
    boardA.castShadow = true;
    this.scene.add(boardA);

    const texB = createSignboardTexture('SEA CAVES →', '#4e6242');
    const boardB = new THREE.Mesh(
      new THREE.BoxGeometry(1.35, 0.34, 0.08),
      createPainterlyMaterial({ map: texB, roughness: 0.85, rimColor: 0xffe4a0 }),
    );
    boardB.position.set(sx + 0.34, sp.y + 1.68, sz + 0.06);
    boardB.rotation.y = -0.16;
    boardB.castShadow = true;
    this.scene.add(boardB);

    // Warm trail lantern hanging beside signpost arm
    const arm = new THREE.Mesh(new THREE.BoxGeometry(0.55, 0.06, 0.06), ironMat);
    arm.position.set(sx + 0.25, sp.y + 2.38, sz);
    this.scene.add(arm);
    const lantern = new THREE.Mesh(
      new THREE.CylinderGeometry(0.11, 0.09, 0.22, 8),
      new THREE.MeshBasicMaterial({ color: 0xffd78e }),
    );
    lantern.position.set(sx + 0.48, sp.y + 2.22, sz);
    this.scene.add(lantern);
    const signLight = new THREE.PointLight(0xffb85c, 4.2, 14, 1.8);
    signLight.position.set(sx + 0.48, sp.y + 2.2, sz + 0.25);
    this.scene.add(signLight);
    this.disposables.push(texA, texB);

    // Irregular multi-tiered swaying coastal conifers (`5` stacked rotated clusters per tree)
    const treeSpecs = [
      { x: 16.5, z: -4.2, scale: 1.15 },
      { x: 21.6, z: -3.8, scale: 1.25 },
      { x: 27.6, z: -4.3, scale: 1.38 },
      { x: 33.2, z: -3.7, scale: 1.25 },
      { x: 38.6, z: -4.4, scale: 1.42 },
      { x: 42.6, z: -3.5, scale: 1.2 },
    ];
    for (const spec of treeSpecs) {
      const p = sampleWorldTerrain(spec.x);
      const grp = new THREE.Group();
      grp.position.set(spec.x, p.y - 0.3, p.z + spec.z);
      const trunk = new THREE.Mesh(new THREE.CylinderGeometry(0.12, 0.24, 5.5 * spec.scale, 7), woodMat);
      trunk.position.y = 2.75 * spec.scale;
      trunk.castShadow = true;
      grp.add(trunk);

      for (let tier = 0; tier < 5; tier++) {
        const cone = new THREE.Mesh(
          new THREE.ConeGeometry((2.15 - tier * 0.34) * spec.scale, 1.95 * spec.scale, 6),
          pineMat,
        );
        cone.scale.set(1.0 + (tier % 2) * 0.14, 1.0, 0.92 + ((tier + 1) % 2) * 0.16);
        cone.rotation.y = tier * 0.65;
        cone.position.y = (2.35 + tier * 0.95) * spec.scale;
        cone.castShadow = true;
        grp.add(cone);
      }
      this.scene.add(grp);
      this.pineTrees.push({ group: grp, phase: spec.x * 0.4 });
    }

    for (const lx of [26, 36]) {
      const lp = sampleWorldTerrain(lx);
      const trailFill = new THREE.PointLight(0x6db6d4, 2.4, 16, 1.8);
      trailFill.position.set(lx, lp.y + 3.2, lp.z + 2.5);
      this.scene.add(trailFill);
    }
  }

  private buildSeaCavesZone(rockMat: THREE.Material): {
    yellowTri: THREE.LineLoop;
    yellowHalo: THREE.Sprite;
    crimsonCrack: THREE.Mesh;
    crimsonMat: THREE.ShaderMaterial;
    emeraldPlane: THREE.Mesh;
    emeraldMat: THREE.ShaderMaterial;
    cornerTris: THREE.LineLoop[];
    riftLight: THREE.PointLight;
    cavePoolMat: THREE.ShaderMaterial;
  } {
    for (let ax = 46; ax <= 64; ax += 3.6) {
      const p = sampleWorldTerrain(ax);
      const rib = new THREE.Mesh(new THREE.DodecahedronGeometry(1.9, 1), rockMat);
      rib.scale.set(1.2, 2.8, 0.9);
      rib.position.set(ax, p.y + 2.6, p.z - 3.9);
      rib.castShadow = true;
      rib.receiveShadow = true;
      this.scene.add(rib);

      const roof = new THREE.Mesh(new THREE.DodecahedronGeometry(2.4, 1), rockMat);
      roof.scale.set(1.4, 0.75, 1.6);
      roof.position.set(ax, p.y + 5.7, p.z - 1.5);
      this.scene.add(roof);

      const stalactite = new THREE.Mesh(new THREE.ConeGeometry(0.28, 1.25, 6), rockMat);
      stalactite.rotation.x = Math.PI;
      stalactite.position.set(ax + 1.1, p.y + 4.7, p.z - 1.8);
      this.scene.add(stalactite);
    }

    const cp = sampleWorldTerrain(55.5);
    const backWall = new THREE.Mesh(new THREE.BoxGeometry(22, 9, 2.2), rockMat);
    backWall.position.set(55, cp.y + 3.5, -5.2);
    backWall.receiveShadow = true;
    this.scene.add(backWall);

    const caveBounceLight = new THREE.PointLight(0x2ca4ba, 3.6, 20, 1.6);
    caveBounceLight.position.set(55.5, cp.y + 2.4, cp.z + 2.8);
    this.scene.add(caveBounceLight);

    // Feathered irregular rocky water puddle (`CavePoolShader`) ringed by mossy basalt stones
    const cavePoolMat = new THREE.ShaderMaterial({
      uniforms: {
        uTime: { value: 0 },
        uRiftColor: { value: new THREE.Color(0xf0d66a) },
        uRiftStrength: { value: 0.4 },
      },
      vertexShader: CavePoolShader.vertexShader,
      fragmentShader: CavePoolShader.fragmentShader,
      transparent: true,
      depthWrite: false,
    });
    const poolGeo = new THREE.PlaneGeometry(5.6, 3.8);
    poolGeo.rotateX(-Math.PI / 2);
    const poolMesh = new THREE.Mesh(poolGeo, cavePoolMat);
    poolMesh.position.set(55.5, cp.y + 0.03, cp.z - 0.15);
    this.scene.add(poolMesh);
    this.disposables.push(poolGeo, cavePoolMat);

    for (let s = 0; s < 10; s++) {
      const a = (s / 10) * Math.PI * 2;
      const stone = new THREE.Mesh(new THREE.DodecahedronGeometry(0.24 + (s % 3) * 0.08, 0), rockMat);
      stone.scale.set(1.25, 0.52, 1.1);
      stone.position.set(55.5 + Math.cos(a) * 2.45, cp.y + 0.05, cp.z - 0.15 + Math.sin(a) * 1.55);
      this.scene.add(stone);
    }

    // True 3-Stage Volumetric 3D Supernatural Rift (`x = 55.5`)
    this.riftGroup.position.set(55.5, cp.y + 2.15, cp.z - 1.3);
    this.scene.add(this.riftGroup);

    // Stage 1: Pulsing pale-gold wireframe equilateral micro-triangle + soft golden aura
    const yPts = [
      new THREE.Vector3(0, 0.72, 0),
      new THREE.Vector3(-0.62, -0.38, 0),
      new THREE.Vector3(0.62, -0.38, 0),
    ];
    const yellowTri = new THREE.LineLoop(
      new THREE.BufferGeometry().setFromPoints(yPts),
      new THREE.LineBasicMaterial({ color: 0xf6de74, transparent: true, opacity: 0.95 }),
    );
    this.riftGroup.add(yellowTri);
    const yellowHalo = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.spriteTex,
        color: 0xf2cf62,
        transparent: true,
        opacity: 0.58,
        blending: THREE.AdditiveBlending,
      }),
    );
    yellowHalo.scale.set(2.3, 2.3, 1);
    this.riftGroup.add(yellowHalo);

    // Stage 2: Jagged animated crimson lightning fracture (`CrimsonTearShader`)
    const crimsonMat = new THREE.ShaderMaterial({
      uniforms: { uTime: { value: 0 } },
      vertexShader: CrimsonTearShader.vertexShader,
      fragmentShader: CrimsonTearShader.fragmentShader,
      transparent: true,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const crimsonCrack = new THREE.Mesh(new THREE.PlaneGeometry(1.8, 3.8), crimsonMat);
    this.riftGroup.add(crimsonCrack);

    // Stage 3: Blazing neon-emerald plasma equilateral triangle (`EmeraldRiftPlasmaShader`)
    const emeraldMat = new THREE.ShaderMaterial({
      uniforms: { uTime: { value: 0 } },
      vertexShader: EmeraldRiftPlasmaShader.vertexShader,
      fragmentShader: EmeraldRiftPlasmaShader.fragmentShader,
      transparent: true,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const emeraldPlane = new THREE.Mesh(new THREE.PlaneGeometry(4.4, 4.2), emeraldMat);
    this.riftGroup.add(emeraldPlane);

    // 3 orbiting bright amber wireframe corner micro-triangles around Stage 3 portal
    const cornerTris: THREE.LineLoop[] = [];
    const cGeo = new THREE.BufferGeometry().setFromPoints([
      new THREE.Vector3(0, 0.36, 0.08),
      new THREE.Vector3(-0.32, -0.22, 0.08),
      new THREE.Vector3(0.32, -0.22, 0.08),
    ]);
    const offsets = [
      [0, 1.85],
      [-1.72, -1.35],
      [1.72, -1.35],
    ];
    for (const [ox, oy] of offsets) {
      const loop = new THREE.LineLoop(
        cGeo,
        new THREE.LineBasicMaterial({ color: 0xffb340, transparent: true, opacity: 0.98 }),
      );
      loop.position.set(ox, oy, 0.08);
      this.riftGroup.add(loop);
      cornerTris.push(loop);
    }

    const riftLight = new THREE.PointLight(0x22ff9a, 1, 28, 1.4);
    riftLight.position.set(0, 0, 1.8);
    this.riftGroup.add(riftLight);
    this.disposables.push(crimsonMat, emeraldMat);

    return {
      yellowTri,
      yellowHalo,
      crimsonCrack,
      crimsonMat,
      emeraldPlane,
      emeraldMat,
      cornerTris,
      riftLight,
      cavePoolMat,
    };
  }

  private buildViaductAndBunkerZone(
    cobbleMat: THREE.Material,
    concreteMat: THREE.Material,
    ironMat: THREE.Material,
  ): {
    loopCurtain: THREE.Mesh;
    loopCurtainMat: THREE.ShaderMaterial;
    bunkerSpillLight: THREE.PointLight;
    bunkerSpillBeam: THREE.Mesh;
    towerBeaconLight: THREE.PointLight;
    towerBeaconMat: THREE.MeshBasicMaterial;
    tapeReelL: THREE.Group;
    tapeReelR: THREE.Group;
  } {
    for (let vx = 67.5; vx <= 77; vx += 3.0) {
      const p = sampleWorldTerrain(vx);
      const pillar = new THREE.Mesh(new THREE.BoxGeometry(0.9, p.y + 1.8, 4.6), cobbleMat);
      pillar.position.set(vx, (p.y - 1.8) * 0.5, p.z);
      pillar.receiveShadow = true;
      this.scene.add(pillar);

      const lampPost = new THREE.Mesh(new THREE.CylinderGeometry(0.06, 0.09, 3.0, 8), ironMat);
      lampPost.position.set(vx, p.y + 1.5, p.z - 2.0);
      lampPost.castShadow = true;
      this.scene.add(lampPost);

      const bulb = new THREE.Mesh(
        new THREE.SphereGeometry(0.16, 8, 8),
        new THREE.MeshBasicMaterial({ color: 0xffd584 }),
      );
      bulb.position.set(vx, p.y + 3.05, p.z - 1.6);
      this.scene.add(bulb);

      const bulbHalo = new THREE.Sprite(
        new THREE.SpriteMaterial({
          map: this.spriteTex,
          color: 0xffcc70,
          transparent: true,
          opacity: 0.65,
          blending: THREE.AdditiveBlending,
        }),
      );
      bulbHalo.scale.set(1.8, 1.8, 1);
      bulbHalo.position.set(vx, p.y + 3.05, p.z - 1.6);
      this.scene.add(bulbHalo);

      const lampLight = new THREE.PointLight(0xffc96c, 3.4, 12, 1.9);
      lampLight.position.set(vx, p.y + 2.95, p.z - 1.5);
      this.scene.add(lampLight);
    }

    // Eerie Vertical VHS/Chronal Distortion Shimmer Curtain (`x = 71.5`, zero pink torus!)
    const lp = sampleWorldTerrain(71.5);
    const loopCurtainMat = new THREE.ShaderMaterial({
      uniforms: {
        uTime: { value: 0 },
        uLocked: { value: 0 },
      },
      vertexShader: LoopCurtainShader.vertexShader,
      fragmentShader: LoopCurtainShader.fragmentShader,
      transparent: true,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const loopCurtain = new THREE.Mesh(new THREE.PlaneGeometry(2.6, 3.6), loopCurtainMat);
    loopCurtain.position.set(71.5, lp.y + 1.8, lp.z - 0.15);
    this.scene.add(loopCurtain);
    // Weathered brass chronal survey plate set into cobblestones
    const surveyPlate = new THREE.Mesh(
      new THREE.CylinderGeometry(0.42, 0.44, 0.04, 16),
      createPainterlyMaterial({ color: 0xa68548, metalness: 0.4, roughness: 0.45 }),
    );
    surveyPlate.position.set(71.5, lp.y + 0.02, lp.z);
    this.scene.add(surveyPlate);
    this.disposables.push(loopCurtainMat);

    // Coastal Signal Bunker Facade (`x = 78.5..88`) + Real Recessed 3D Interior Room (`depth = 4.6m`)
    const bp = sampleWorldTerrain(81);
    const wallLeft = new THREE.Mesh(new THREE.BoxGeometry(2.6, 4.4, 2.2), concreteMat);
    wallLeft.position.set(78.6, bp.y + 2.2, bp.z - 2.5);
    wallLeft.castShadow = true;
    wallLeft.receiveShadow = true;
    this.scene.add(wallLeft);

    const wallRight = new THREE.Mesh(new THREE.BoxGeometry(6.8, 4.4, 2.2), concreteMat);
    wallRight.position.set(84.9, bp.y + 2.2, bp.z - 2.5);
    wallRight.castShadow = true;
    wallRight.receiveShadow = true;
    this.scene.add(wallRight);

    const lintel = new THREE.Mesh(new THREE.BoxGeometry(11.6, 1.4, 2.4), concreteMat);
    lintel.position.set(82.8, bp.y + 3.9, bp.z - 2.5);
    lintel.castShadow = true;
    this.scene.add(lintel);

    // 3D Recessed Concrete Interior Room behind Bunker Door (`z = -2.2 .. -6.8`)
    const intFloor = new THREE.Mesh(new THREE.BoxGeometry(4.2, 0.2, 4.8), concreteMat);
    intFloor.position.set(80.7, bp.y - 0.1, bp.z - 4.6);
    intFloor.receiveShadow = true;
    this.scene.add(intFloor);

    const intBack = new THREE.Mesh(new THREE.BoxGeometry(4.4, 4.2, 0.4), concreteMat);
    intBack.position.set(80.7, bp.y + 2.0, bp.z - 6.8);
    intBack.receiveShadow = true;
    this.scene.add(intBack);

    const intSideL = new THREE.Mesh(new THREE.BoxGeometry(0.3, 4.2, 4.8), concreteMat);
    intSideL.position.set(79.6, bp.y + 2.0, bp.z - 4.5);
    this.scene.add(intSideL);

    const intSideR = new THREE.Mesh(new THREE.BoxGeometry(0.3, 4.2, 4.8), concreteMat);
    intSideR.position.set(81.8, bp.y + 2.0, bp.z - 4.5);
    this.scene.add(intSideR);

    // Interior equipment desk, radio rack silhouette & overhead warm tungsten cage bulb
    const intDesk = new THREE.Mesh(new THREE.BoxGeometry(1.7, 0.88, 0.8), ironMat);
    intDesk.position.set(80.85, bp.y + 0.44, bp.z - 5.4);
    this.scene.add(intDesk);

    const intRack = new THREE.Mesh(new THREE.BoxGeometry(0.7, 2.2, 0.65), ironMat);
    intRack.position.set(80.05, bp.y + 1.1, bp.z - 5.6);
    this.scene.add(intRack);

    const intBulb = new THREE.Mesh(
      new THREE.SphereGeometry(0.14, 8, 8),
      new THREE.MeshBasicMaterial({ color: 0xffe09c }),
    );
    intBulb.position.set(80.75, bp.y + 2.75, bp.z - 4.4);
    this.scene.add(intBulb);

    const intLight = new THREE.PointLight(0xffcf78, 8.5, 11, 1.5);
    intLight.position.set(80.75, bp.y + 2.5, bp.z - 4.4);
    this.scene.add(intLight);

    // Hinged Steel Blast Door (`x = 80.7`) + Diagonal Additive Warm Light Spill Beam across cobblestones
    this.bunkerDoorPivot.position.set(79.9, bp.y, bp.z - 1.5);
    this.scene.add(this.bunkerDoorPivot);
    const doorSlab = new THREE.Mesh(new THREE.BoxGeometry(1.55, 2.95, 0.16), ironMat);
    doorSlab.position.set(0.77, 1.48, 0);
    doorSlab.castShadow = true;
    this.bunkerDoorPivot.add(doorSlab);

    const bunkerSpillLight = new THREE.PointLight(0xffd78e, 0.2, 16, 1.6);
    bunkerSpillLight.position.set(80.75, bp.y + 1.85, bp.z - 1.0);
    this.scene.add(bunkerSpillLight);

    const spillGeo = new THREE.CylinderGeometry(0.95, 2.1, 4.2, 12, 1, true);
    spillGeo.translate(0, -2.1, 0);
    const spillMat = new THREE.ShaderMaterial({
      uniforms: {
        uTime: { value: 0 },
        uColor: { value: new THREE.Color(0xffd78e) },
        uOpacity: { value: 0.28 },
      },
      vertexShader: VolumetricBeamShader.vertexShader,
      fragmentShader: VolumetricBeamShader.fragmentShader,
      transparent: true,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const bunkerSpillBeam = new THREE.Mesh(spillGeo, spillMat);
    bunkerSpillBeam.position.set(80.75, bp.y + 2.55, bp.z - 1.5);
    bunkerSpillBeam.rotation.x = 0.88;
    bunkerSpillBeam.visible = false;
    this.scene.add(bunkerSpillBeam);
    this.disposables.push(spillGeo, spillMat);

    // Authentic 1947 Military Analog Reel-to-Reel Tape Console (`x = 83.4`)
    const tp = sampleWorldTerrain(83.4);
    const consoleTex = createTapeConsoleTexture();
    const cabinetMat = createPainterlyMaterial({
      color: 0x38413a,
      roughness: 0.72,
      metalness: 0.15,
      rimColor: 0x98b4a8,
    });
    const consoleBody = new THREE.Mesh(new THREE.BoxGeometry(1.22, 1.32, 0.72), cabinetMat);
    consoleBody.position.set(83.4, tp.y + 0.66, tp.z - 1.25);
    consoleBody.castShadow = true;
    this.scene.add(consoleBody);

    const facePanel = new THREE.Mesh(
      new THREE.PlaneGeometry(1.08, 1.12),
      new THREE.MeshBasicMaterial({ map: consoleTex }),
    );
    facePanel.position.set(83.4, tp.y + 0.72, tp.z - 0.88);
    this.scene.add(facePanel);
    this.disposables.push(consoleTex);

    const makeSpokedReel = (rx: number): THREE.Group => {
      const grp = new THREE.Group();
      grp.position.set(rx, tp.y + 0.88, tp.z - 0.83);
      const flange = new THREE.Mesh(
        new THREE.RingGeometry(0.06, 0.19, 18),
        createPainterlyMaterial({ color: 0xbac4c2, metalness: 0.3, roughness: 0.4, side: THREE.DoubleSide }),
      );
      grp.add(flange);
      for (let sp = 0; sp < 3; sp++) {
        const spoke = new THREE.Mesh(new THREE.BoxGeometry(0.032, 0.32, 0.025), ironMat);
        spoke.rotation.z = (sp * Math.PI) / 3;
        grp.add(spoke);
      }
      const hub = new THREE.Mesh(
        new THREE.CylinderGeometry(0.055, 0.055, 0.04, 10),
        createPainterlyMaterial({ color: 0xd8a648, roughness: 0.4 }),
      );
      hub.rotation.x = Math.PI * 0.5;
      grp.add(hub);
      this.scene.add(grp);
      return grp;
    };
    const tapeReelL = makeSpokedReel(83.14);
    const tapeReelR = makeSpokedReel(83.66);

    // Steel Radio Tower (`x = 86.4`) with blinking crimson aircraft beacon
    const tw = sampleWorldTerrain(86.4);
    const mast = new THREE.Mesh(new THREE.CylinderGeometry(0.12, 0.45, 9.8, 4), ironMat);
    mast.position.set(86.4, tw.y + 4.9, tw.z - 2.4);
    mast.castShadow = true;
    this.scene.add(mast);

    const towerBeaconMat = new THREE.MeshBasicMaterial({ color: 0xff2828 });
    const beaconBulb = new THREE.Mesh(new THREE.SphereGeometry(0.22, 10, 10), towerBeaconMat);
    beaconBulb.position.set(86.4, tw.y + 9.9, tw.z - 2.4);
    this.scene.add(beaconBulb);

    const towerBeaconLight = new THREE.PointLight(0xff2828, 3.8, 16, 1.8);
    towerBeaconLight.position.set(86.4, tw.y + 9.8, tw.z - 2.2);
    this.scene.add(towerBeaconLight);

    return {
      loopCurtain,
      loopCurtainMat,
      bunkerSpillLight,
      bunkerSpillBeam,
      towerBeaconLight,
      towerBeaconMat,
      tapeReelL,
      tapeReelR,
    };
  }

  private buildAmbientFireflies(): THREE.Points {
    const count = 48;
    const pos = new Float32Array(count * 3);
    for (let i = 0; i < count; i++) {
      const fx = -16 + (i / count) * 102;
      const p = sampleWorldTerrain(fx);
      const bx = fx;
      const by = p.y + 0.8 + Math.random() * 2.1;
      const bz = p.z + (Math.random() - 0.5) * 3.0;
      this.fireflySeeds.push({ baseX: bx, baseY: by, baseZ: bz, phase: Math.random() * 6.28 });
      pos[i * 3] = bx;
      pos[i * 3 + 1] = by;
      pos[i * 3 + 2] = bz;
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
    const mat = new THREE.PointsMaterial({
      size: 0.24,
      map: this.spriteTex,
      color: 0x76f0d4,
      transparent: true,
      opacity: 0.65,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const pts = new THREE.Points(geo, mat);
    this.scene.add(pts);
    this.disposables.push(geo, mat);
    return pts;
  }

  private registerInteractables(): void {
    const push = (
      id: string,
      label: string,
      actionHint: string,
      x: number,
      yOff: number,
      zOff: number,
      radius: number,
      kind: Interactable3D['kind'],
    ) => {
      const p = sampleWorldTerrain(x);
      this.interactables.push({
        id,
        label,
        actionHint,
        worldPos: new THREE.Vector3(x, p.y + yOff, p.z + zOff),
        radius,
        zone: p.zone,
        kind,
        targetX: x,
      });
    };

    push('talk_toby', 'TOBY', 'TALK TO TOBY', -14.5, 1.65, 0, 2.2, 'talk');
    push('bonfire', 'BONFIRE', 'SIT BY BONFIRE', 9.5, 0.9, -0.5, 2.4, 'bonfire');
    push('rock_skip', 'SKIPPING STONES', 'SKIP A STONE', 16.5, 0.65, -1.0, 2.4, 'rock_skip');
    push('signpost', 'TRAIL SIGN', 'READ SIGNPOST', 24.5, 2.25, -0.85, 2.3, 'signpost');
    push('sea_cave_rift', 'CAVERN RIFT', 'TUNE CAVE RIFT', 55.5, 2.1, -1.2, 3.2, 'rift');
    push('field_log_1', 'FIELD LOG', 'READ CLARA LOG', 61.2, 0.75, -0.4, 2.1, 'log');
    push('bunker_door', 'BUNKER DOOR', 'OPEN BUNKER DOOR', 80.7, 1.65, -1.3, 2.4, 'door');
    push('tape_deck', '1947 TAPE DECK', 'SYNC TAPE REEL', 83.4, 1.25, -0.9, 2.3, 'tape_reel');
    push('signal_tower', 'SIGNAL TOWER', 'INSPECT TOWER', 86.4, 2.2, -1.8, 2.6, 'tower');
  }

  public getZone(x: number): ZoneId {
    return sampleWorldTerrain(x).zone;
  }

  public getTerrainPoint(x: number): TerrainSample {
    return sampleWorldTerrain(x);
  }

  public setHoverInteractable(id: string | null): void {
    this.hoveredId = id;
  }

  public setRiftStage(stage: 0 | 1 | 2 | 3 | 4): void {
    this.riftStage = stage;
  }

  public setBunkerDoorOpen(open: boolean): void {
    this.bunkerDoorOpen = open;
  }

  public triggerRockSkip(): void {
    this.skipTimer = 0;
  }

  public setBonfireLit(lit: boolean): void {
    this.bonfireLit = lit;
  }

  public setLoopAnomalyActive(active: boolean): void {
    this.loopAnomalyActive = active;
  }

  public update(
    dt: number,
    elapsed: number,
    playerX: number,
    radioOpen: boolean,
    radioFreqTenths: number,
    possession: number,
    flashback: number,
  ): void {
    const safeDt = Math.max(1 / 240, Math.min(0.1, dt));
    const sample = sampleWorldTerrain(playerX);

    this.sunLight.position.set(playerX - 10, 22, 14);
    this.sunLight.target.position.set(playerX, sample.y, 0);
    this.sunLight.target.updateMatrixWorld();

    const baseSky = new THREE.Color(sample.zone === 'sea_caves' ? 0x08151c : 0x0c1e28);
    if (flashback > 0.01) baseSky.lerp(new THREE.Color(0x52391c), flashback * 0.85);
    if (possession > 0.01) baseSky.lerp(new THREE.Color(0x3a0b0e), possession * 0.85);
    this.scene.background = baseSky;
    (this.scene.fog as THREE.FogExp2).color.copy(baseSky);
    (this.scene.fog as THREE.FogExp2).density = sample.zone === 'sea_caves' ? 0.012 : 0.0078;

    this.skyMat.uniforms.uTime.value = elapsed;
    this.skyMat.uniforms.uFlashback.value = flashback;
    this.skyMat.uniforms.uPossession.value = possession;

    for (const mb of this.mistBands) {
      mb.mesh.position.x = mb.baseX + Math.sin(elapsed * mb.speed) * 4.5;
    }

    const beamAngle = elapsed * 0.34;
    this.lighthousePivot.rotation.y = -beamAngle;
    this.oceanMat.uniforms.uTime.value = elapsed;
    this.oceanMat.uniforms.uBeamAngle.value = beamAngle;
    this.oceanMat.uniforms.uFlashback.value = flashback;
    this.oceanMat.uniforms.uPossession.value = possession;

    this.pierLampLight.intensity = 5.2 + Math.sin(elapsed * 5.2) * 0.35;

    // Campfire radial sprite embers
    const emberAttr = this.emberPoints.geometry.getAttribute('position') as THREE.BufferAttribute;
    if (this.bonfireLit) {
      this.bonfireLight.intensity = 6.0 + Math.sin(elapsed * 13.7) * 0.9 + Math.cos(elapsed * 21.1) * 0.45;
      this.emberPoints.visible = true;
      for (let i = 0; i < this.emberSeeds.length; i++) {
        const s = this.emberSeeds[i];
        const y = (elapsed * s.speed + s.phase) % 2.4;
        emberAttr.setXYZ(
          i,
          Math.sin(elapsed * 2.4 + s.phase) * s.radius,
          0.25 + y,
          Math.cos(elapsed * 2.1 + s.phase) * s.radius,
        );
      }
      emberAttr.needsUpdate = true;
    } else {
      this.bonfireLight.intensity = 0;
      this.emberPoints.visible = false;
    }

    // Coastal firefly drift
    const ffAttr = this.fireflyPoints.geometry.getAttribute('position') as THREE.BufferAttribute;
    for (let i = 0; i < this.fireflySeeds.length; i++) {
      const f = this.fireflySeeds[i];
      ffAttr.setXYZ(
        i,
        f.baseX + Math.sin(elapsed * 0.7 + f.phase) * 0.55,
        f.baseY + Math.cos(elapsed * 1.1 + f.phase) * 0.35,
        f.baseZ + Math.sin(elapsed * 0.9 + f.phase) * 0.3,
      );
    }
    ffAttr.needsUpdate = true;

    for (const tree of this.pineTrees) {
      tree.group.rotation.z = Math.sin(elapsed * 1.15 + tree.phase) * 0.024;
    }

    if (this.skipTimer >= 0) {
      this.skipTimer += safeDt * 0.9;
      const t = this.skipTimer;
      if (t >= 1) {
        this.skipTimer = -1;
        this.skipStone.visible = false;
        for (const r of this.skipRipples) r.visible = false;
      } else {
        const sx = 16.5 + t * 5.5;
        const sz = -1.2 - t * 6.8;
        const sy = 0.14 + Math.abs(Math.sin(t * Math.PI * 4)) * (1 - t) * 0.58;
        this.skipStone.visible = true;
        this.skipStone.position.set(sx, sy, sz);
        this.skipStone.rotation.y = elapsed * 24;

        for (let i = 0; i < this.skipRipples.length; i++) {
          const hitT = (i + 0.5) / 4;
          const r = this.skipRipples[i];
          if (t >= hitT) {
            const age = t - hitT;
            r.visible = true;
            r.position.set(16.5 + hitT * 5.5, 0.05, -1.2 - hitT * 6.8);
            const sc = 0.4 + age * 4.2;
            r.scale.set(sc, sc, sc);
            (r.material as THREE.MeshBasicMaterial).opacity = Math.max(0, 0.68 - age * 1.5);
          } else {
            r.visible = false;
          }
        }
      }
    }

    // 3-Stage Volumetric Sea Caves Rift + Feathered Rocky Pool
    const st = this.riftStage;
    this.riftYellowTri.visible = st <= 1;
    this.riftYellowHalo.visible = st <= 1;
    if (st <= 1) {
      this.riftYellowTri.rotation.y = elapsed * 0.9;
      const sc = 0.95 + Math.sin(elapsed * 3.5) * 0.08;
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

    this.riftLight.intensity = st <= 1 ? 1.8 : st === 2 ? 9.5 + Math.sin(elapsed * 18) * 2.5 : 16.0;
    this.riftLight.color.setHex(st <= 1 ? 0xf6de74 : st === 2 ? 0xff2a38 : 0x22ff9a);

    this.cavePoolMat.uniforms.uTime.value = elapsed;
    this.cavePoolMat.uniforms.uRiftColor.value.setHex(
      st <= 1 ? 0xf6de74 : st === 2 ? 0xff2a38 : 0x22ff9a,
    );
    this.cavePoolMat.uniforms.uRiftStrength.value = st <= 1 ? 0.35 : st === 2 ? 0.72 : 1.05;

    // Viaduct Chronal Shimmer Curtain
    this.loopCurtain.visible = this.loopAnomalyActive;
    if (this.loopAnomalyActive) {
      this.loopCurtainMat.uniforms.uTime.value = elapsed;
      const nearCounter = radioOpen && Math.abs(radioFreqTenths - 989) <= 4;
      this.loopCurtainMat.uniforms.uLocked.value = nearCounter ? 1 : 0;
    }

    // Hinged Steel Bunker Door & Volumetric Warm Spill Beam
    const targetDoorAngle = this.bunkerDoorOpen ? -1.45 : 0;
    this.bunkerDoorAngle += (targetDoorAngle - this.bunkerDoorAngle) * Math.min(1, safeDt * 7.5);
    this.bunkerDoorPivot.rotation.y = this.bunkerDoorAngle;
    this.bunkerSpillLight.intensity = this.bunkerDoorOpen ? 7.5 : 0.25;
    this.bunkerSpillBeam.visible = this.bunkerDoorAngle < -0.25;

    this.tapeReelL.rotation.z = -elapsed * 1.4;
    this.tapeReelR.rotation.z = -elapsed * 1.4;

    const beaconPulse = Math.sin(elapsed * 3.1) > 0.25 ? 1 : 0.12;
    this.towerBeaconLight.intensity = 4.2 * beaconPulse;
    this.towerBeaconMat.color.setHex(beaconPulse > 0.5 ? 0xff2b2b : 0x551010);

    const hovered = this.hoveredId
      ? this.interactables.find((it) => it.id === this.hoveredId)
      : undefined;
    const hMat = this.hoverHalo.material as THREE.MeshBasicMaterial;
    if (hovered) {
      const hp = sampleWorldTerrain(hovered.targetX);
      this.hoverHalo.position.set(hovered.worldPos.x, hp.y + 0.04, hovered.worldPos.z);
      hMat.opacity = 0.72 + Math.sin(elapsed * 6) * 0.18;
    } else {
      hMat.opacity = 0;
    }
  }

  public dispose(): void {
    for (const d of this.disposables) d.dispose();
  }
}
