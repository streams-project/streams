import * as THREE from 'three';
import { GLTFLoader, type GLTF } from 'three/examples/jsm/loaders/GLTFLoader.js';
import * as SkeletonUtils from 'three/examples/jsm/utils/SkeletonUtils.js';
import type { DynamicLight3D } from './rig.js';

export type CharacterClipName = 'idle' | 'walk' | 'jog' | 'talk' | 'radio' | 'jump';

export interface Character3DInstance {
  readonly root: THREE.Group;
  readonly modelRoot: THREE.Group;
  readonly mixer: THREE.AnimationMixer;
  readonly headBone: THREE.Object3D | null;
  readonly rightHandBone: THREE.Object3D | null;
  readonly isGhost: boolean;
  playClip: (name: CharacterClipName, timeScale?: number) => void;
  updateLighting: (
    lights: DynamicLight3D[],
    ambientColor: THREE.Color,
    ambientIntensity: number,
  ) => void;
  dispose: () => void;
}

/**
 * Pacific Northwest gouache character palettes mapped directly onto Quaternius GLB material slots.
 */
const CHARACTER_MATERIAL_PALETTES: Record<string, Record<string, string>> = {
  maren: {
    hair: '#2d7484',
    hairbase: '#2d7484',
    jacket: '#a8442f',
    lightjacket: '#b8533b',
    shirt: '#a8442f',
    pants: '#344c63',
    socks: '#34241a',
    skin: '#cca386',
    eyes: '#1c222a',
    eyebrows: '#1c222a',
  },
  toby: {
    hair: '#5c3b28',
    shirt: '#547367',
    pants: '#2f4558',
    skin: '#caa185',
    eyes: '#1c222a',
  },
  theo: {
    hair: '#4d3222',
    shirt: '#b87d2e',
    pants: '#364a60',
    skin: '#cca386',
    eyes: '#1c222a',
  },
  nadia: {
    hair: '#241f28',
    hairbase: '#241f28',
    jacket: '#6e2c42',
    lightjacket: '#7c364d',
    shirt: '#262932',
    pants: '#252932',
    skin: '#cda489',
    eyes: '#1c222a',
    eyebrows: '#1c222a',
  },
  iris: {
    hair: '#523426',
    dress: '#225c62',
    shoes: '#3a2d24',
    skin: '#cba286',
    eyes: '#1c222a',
  },
  callum: {
    hair: '#8de0ee',
    hair2: '#f0c97a',
    shirt: '#78cbe0',
    shirt2: '#f0c97a',
    pants: '#589db8',
    socks: '#78cbe0',
    shoes: '#6ca4be',
    skin: '#b8e8f2',
    eyes: '#1c222a',
  },
};

const gltfCache = new Map<string, Promise<GLTF | null>>();
const gltfLoader = new GLTFLoader();
let availableModelsPromise: Promise<Set<string>> | null = null;
let sharedToonGradient: THREE.DataTexture | null = null;

function discoverAvailableModels(): Promise<Set<string>> {
  if (availableModelsPromise) return availableModelsPromise;
  availableModelsPromise = (async (): Promise<Set<string>> => {
    const found = new Set<string>();
    if (typeof fetch !== 'function') return found;
    try {
      const res = await fetch('assets/models/');
      if (!res.ok) return found;
      const html = (await res.text()).toLowerCase();
      for (const name of ['maren', 'toby', 'theo', 'nadia', 'iris', 'callum']) {
        if (html.includes(`${name}.glb`)) {
          found.add(name);
        }
      }
    } catch {
      // Ignore offline/non-directory environments cleanly
    }
    return found;
  })();
  return availableModelsPromise;
}

function getToonGradientMap(): THREE.DataTexture {
  if (sharedToonGradient) return sharedToonGradient;
  // 3-band painterly gouache shading ramp
  const tones = new Uint8Array([
    108, 114, 126, 255,
    194, 198, 204, 255,
    255, 255, 252, 255,
  ]);
  const tex = new THREE.DataTexture(tones, 3, 1, THREE.RGBAFormat);
  tex.minFilter = THREE.NearestFilter;
  tex.magFilter = THREE.NearestFilter;
  tex.generateMipmaps = false;
  tex.needsUpdate = true;
  sharedToonGradient = tex;
  return tex;
}

async function fetchCachedGltf(id: string): Promise<GLTF | null> {
  const key = id.toLowerCase();
  const existing = gltfCache.get(key);
  if (existing) return existing;

  const promise = (async (): Promise<GLTF | null> => {
    try {
      const available = await discoverAvailableModels();
      if (!available.has(key)) return null;

      const url = `assets/models/${key}.glb`;
      const res = await fetch(url);
      if (!res.ok) return null;
      const buf = await res.arrayBuffer();
      return await new Promise<GLTF | null>((resolve) => {
        gltfLoader.parse(
          buf,
          'assets/models/',
          (gltf) => resolve(gltf),
          () => resolve(null),
        );
      });
    } catch {
      return null;
    }
  })();

  gltfCache.set(key, promise);
  return promise;
}

function findNamedBone(root: THREE.Object3D, patterns: RegExp[]): THREE.Object3D | null {
  let matched: THREE.Object3D | null = null;
  root.traverse((obj) => {
    if (matched) return;
    const name = obj.name || '';
    for (const pat of patterns) {
      if (pat.test(name)) {
        matched = obj;
        return;
      }
    }
  });
  return matched;
}

function buildClipMap(
  mixer: THREE.AnimationMixer,
  animations: THREE.AnimationClip[],
): Partial<Record<CharacterClipName, THREE.AnimationAction>> {
  const map: Partial<Record<CharacterClipName, THREE.AnimationAction>> = {};
  if (animations.length === 0) return map;

  const findClip = (pat: RegExp): THREE.AnimationClip | undefined =>
    animations.find((c) => pat.test(c.name.toLowerCase()));

  const idleClip = findClip(/idle|stand|breath/) ?? animations[0];
  const walkClip = findClip(/walk|stride|move/);
  const jogClip = findClip(/jog|run|sprint/) ?? walkClip;
  // Use Idle + procedural head nod for talk instead of Clapping
  const talkClip = findClip(/talk|speak|chat|converse/) ?? idleClip;
  const radioClip = findClip(/radio|tune|hold/) ?? idleClip;
  const jumpClip = findClip(/jump|leap|hop/) ?? walkClip ?? idleClip;

  if (idleClip) map.idle = mixer.clipAction(idleClip);
  if (walkClip) map.walk = mixer.clipAction(walkClip);
  if (jogClip) map.jog = mixer.clipAction(jogClip);
  if (talkClip) map.talk = mixer.clipAction(talkClip);
  if (radioClip) map.radio = mixer.clipAction(radioClip);
  if (jumpClip) map.jump = mixer.clipAction(jumpClip);

  return map;
}

function createInkOutlineMaterial(): THREE.MeshBasicMaterial {
  const mat = new THREE.MeshBasicMaterial({
    color: 0x141923,
    side: THREE.BackSide,
    transparent: true,
    opacity: 0.88,
  });
  mat.onBeforeCompile = (shader) => {
    shader.vertexShader = shader.vertexShader.replace(
      '#include <begin_vertex>',
      `#include <begin_vertex>
      transformed += normalize(objectNormal) * 0.010;`,
    );
  };
  return mat;
}

/**
 * Loads `assets/models/<id>.glb`, normalizes bounding height to `baseHeight` with boot soles
 * resting cleanly at `y = 0`, applies Breakwater Point's Breakwater gouache 3-band toon palette
 * + dynamic rim lighting + skeletally bound dark-ink silhouette outline, and exposes an AnimationMixer.
 */
export async function loadCharacter3D(
  id: string,
  baseHeight = 2.15,
): Promise<Character3DInstance | null> {
  const gltf = await fetchCachedGltf(id);
  if (!gltf) return null;

  const charKey = id.toLowerCase();
  const isGhost = charKey === 'callum';
  const palette = CHARACTER_MATERIAL_PALETTES[charKey] ?? {};

  const cloned = SkeletonUtils.clone(gltf.scene);
  const root = new THREE.Group();
  const modelRoot = new THREE.Group();
  root.add(modelRoot);
  modelRoot.add(cloned);

  // Compute unscaled bounds and normalize height to `baseHeight` with lowest vertex at `y = 0`
  modelRoot.updateMatrixWorld(true);
  const rawBox = new THREE.Box3().setFromObject(cloned);
  const rawHeight = Math.max(0.05, rawBox.max.y - rawBox.min.y);
  const normScale = baseHeight / rawHeight;
  const centerX = (rawBox.min.x + rawBox.max.x) * 0.5;
  const centerZ = (rawBox.min.z + rawBox.max.z) * 0.5;
  cloned.scale.multiplyScalar(normScale);
  cloned.position.set(
    -centerX * normScale,
    -rawBox.min.y * normScale,
    -centerZ * normScale,
  );

  const gradientMap = getToonGradientMap();
  const toonMaterials: Array<{ mat: THREE.MeshToonMaterial; baseEmissive: THREE.Color }> = [];
  const outlineMaterials: THREE.Material[] = [];
  const meshesToOutline: THREE.Mesh[] = [];

  const convertToStylizedToon = (
    srcMat: THREE.Material | undefined,
    hasVertexColors: boolean,
  ): THREE.MeshToonMaterial => {
    const matName = (srcMat?.name || '').toLowerCase().trim();
    const overrideHex = palette[matName];
    const std = srcMat as THREE.MeshStandardMaterial | undefined;
    const map = std && 'map' in std ? std.map : null;
    if (map) {
      map.colorSpace = THREE.SRGBColorSpace;
      map.needsUpdate = true;
    }

    const baseColor = overrideHex
      ? new THREE.Color(overrideHex)
      : std && 'color' in std && std.color
        ? std.color.clone()
        : new THREE.Color(0xdce4e6);

    const emissiveCol = isGhost
      ? new THREE.Color(matName.includes('2') ? 0xf0c97a : 0x5cc4dc)
      : new THREE.Color(0x000000);

    const toonMat = new THREE.MeshToonMaterial({
      name: srcMat?.name || 'toon',
      color: baseColor,
      map: overrideHex ? null : map ?? null,
      gradientMap,
      vertexColors: overrideHex ? false : hasVertexColors,
      emissive: emissiveCol,
      emissiveIntensity: isGhost ? 0.42 : 0.16,
      transparent: isGhost,
      opacity: isGhost ? 0.68 : 1.0,
      side: THREE.DoubleSide,
    });

    toonMaterials.push({
      mat: toonMat,
      baseEmissive: toonMat.emissive.clone(),
    });
    return toonMat;
  };

  cloned.traverse((node) => {
    const mesh = node as THREE.Mesh;
    if (!mesh.isMesh) return;
    mesh.castShadow = !isGhost;
    mesh.receiveShadow = true;

    const hasVertexColors = Boolean(mesh.geometry?.attributes?.color);
    if (Array.isArray(mesh.material)) {
      mesh.material = mesh.material.map((m) => convertToStylizedToon(m, hasVertexColors));
    } else {
      mesh.material = convertToStylizedToon(mesh.material, hasVertexColors);
    }

    if (!isGhost) {
      meshesToOutline.push(mesh);
    }
  });

  // Add dark-ink backface silhouette outline bound identically across all primitive material slots
  for (const srcMesh of meshesToOutline) {
    const outlineMat = createInkOutlineMaterial();
    outlineMaterials.push(outlineMat);
    const matAssign: THREE.Material | THREE.Material[] = Array.isArray(srcMesh.material)
      ? srcMesh.material.map(() => outlineMat)
      : outlineMat;

    const skinned = srcMesh as THREE.SkinnedMesh;
    if (skinned.isSkinnedMesh && skinned.skeleton) {
      const outlineMesh = new THREE.SkinnedMesh(skinned.geometry, matAssign);
      outlineMesh.name = `${skinned.name}_ink_outline`;
      outlineMesh.castShadow = false;
      outlineMesh.receiveShadow = false;
      outlineMesh.bind(skinned.skeleton, skinned.bindMatrix);
      outlineMesh.position.copy(skinned.position);
      outlineMesh.rotation.copy(skinned.rotation);
      outlineMesh.scale.copy(skinned.scale);
      skinned.parent?.add(outlineMesh);
    } else {
      const outlineMesh = new THREE.Mesh(srcMesh.geometry, matAssign);
      outlineMesh.name = `${srcMesh.name}_ink_outline`;
      outlineMesh.castShadow = false;
      outlineMesh.receiveShadow = false;
      outlineMesh.position.copy(srcMesh.position);
      outlineMesh.rotation.copy(srcMesh.rotation);
      outlineMesh.scale.copy(srcMesh.scale);
      srcMesh.parent?.add(outlineMesh);
    }
  }

  const mixer = new THREE.AnimationMixer(cloned);
  const clips = buildClipMap(mixer, gltf.animations);
  let activeClipName: CharacterClipName | null = null;
  let activeAction: THREE.AnimationAction | null = null;

  if (clips.idle) {
    activeClipName = 'idle';
    activeAction = clips.idle;
    activeAction.play();
  }

  const headBone = findNamedBone(cloned, [/head/i, /neck/i]);
  const rightHandBone = findNamedBone(cloned, [
    /middlehand\.r/i,
    /righthand/i,
    /hand[_.\- ]?r\b/i,
    /r[_.\- ]?hand/i,
    /wrist[_.\- ]?r/i,
  ]);

  const tmpPos = new THREE.Vector3();
  const tmpTint = new THREE.Color();

  return {
    root,
    modelRoot,
    mixer,
    headBone,
    rightHandBone,
    isGhost,
    playClip: (name: CharacterClipName, timeScale = 1.0): void => {
      const target = clips[name] ?? clips.idle;
      if (!target) return;
      target.setEffectiveTimeScale(timeScale);
      if (activeAction === target && activeClipName === name) return;
      if (activeAction && activeAction !== target) {
        activeAction.fadeOut(0.18);
      }
      target.reset();
      target.setEffectiveWeight(1);
      target.fadeIn(0.18);
      target.play();
      activeAction = target;
      activeClipName = name;
    },
    updateLighting: (
      lights: DynamicLight3D[],
      ambientColor: THREE.Color,
      ambientIntensity: number,
    ): void => {
      root.getWorldPosition(tmpPos);
      tmpPos.y += baseHeight * 0.5;

      tmpTint.copy(ambientColor).multiplyScalar(Math.min(0.28, ambientIntensity * 0.14));
      for (const l of lights) {
        const dist = tmpPos.distanceTo(l.position);
        const att = Math.pow(Math.max(0, 1 - dist / Math.max(0.5, l.radius)), 1.6);
        if (att > 0.01) {
          const c = l.color instanceof THREE.Color ? l.color : new THREE.Color(l.color);
          const w = Math.min(0.22, att * l.intensity * 0.14);
          tmpTint.r = Math.min(0.9, tmpTint.r + c.r * w);
          tmpTint.g = Math.min(0.9, tmpTint.g + c.g * w);
          tmpTint.b = Math.min(0.9, tmpTint.b + c.b * w);
        }
      }

      for (const entry of toonMaterials) {
        entry.mat.emissive.copy(entry.baseEmissive).add(tmpTint);
        entry.mat.emissiveIntensity = isGhost ? 0.42 : 0.16;
      }
    },
    dispose: (): void => {
      mixer.stopAllAction();
      for (const entry of toonMaterials) entry.mat.dispose();
      for (const m of outlineMaterials) m.dispose();
    },
  };
}
