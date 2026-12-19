import * as THREE from 'three';
import { createPainterlyFabricTexture, createPainterlyMaterial } from './textures.js';
import type { SurfaceKind } from './world3d.js';

export type CharacterId = 'Maren' | 'Toby' | 'Theo' | 'Nadia' | 'Iris' | 'Callum';

export interface RigUpdateInput {
  dt: number;
  vx: number;
  facing: 1 | -1;
  lookTarget?: THREE.Vector3 | null;
  speaking: boolean;
  holdingRadio: boolean;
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

type HairStyle = 'bob' | 'tousled' | 'beanie' | 'ponytail';
type CollarType = 'parka' | 'scarf' | 'folded' | 'shirt';

interface CharacterAppearance {
  coat: string;
  pants: string;
  skin: string;
  hair: string;
  boots: string;
  accent: string;
  heightScale: number;
  hairStyle: HairStyle;
  collarType: CollarType;
  daypack?: boolean;
  crossbody?: boolean;
  ghostly?: boolean;
}

const APPEARANCES: Record<CharacterId, CharacterAppearance> = {
  Maren: {
    coat: '#235e6b',
    pants: '#283644',
    skin: '#e2ba9b',
    hair: '#183f4d',
    boots: '#462c1e',
    accent: '#3e8494',
    heightScale: 1.0,
    hairStyle: 'bob',
    collarType: 'parka',
  },
  Toby: {
    coat: '#7d3430',
    pants: '#26303d',
    skin: '#daab88',
    hair: '#452c1e',
    boots: '#2d231d',
    accent: '#ded5c1',
    heightScale: 1.03,
    hairStyle: 'tousled',
    collarType: 'shirt',
    daypack: true,
  },
  Theo: {
    coat: '#48593d',
    pants: '#242930',
    skin: '#e2bc9d',
    hair: '#3a2920',
    boots: '#2c221b',
    accent: '#b46b28',
    heightScale: 1.06,
    hairStyle: 'beanie',
    collarType: 'folded',
  },
  Nadia: {
    coat: '#2b303a',
    pants: '#1e2128',
    skin: '#cfa284',
    hair: '#34192b',
    boots: '#19171c',
    accent: '#6a3246',
    heightScale: 0.98,
    hairStyle: 'bob',
    collarType: 'scarf',
  },
  Iris: {
    coat: '#4d6653',
    pants: '#2a2f35',
    skin: '#e2baa0',
    hair: '#783c24',
    boots: '#33251d',
    accent: '#8a6b4e',
    heightScale: 0.96,
    hairStyle: 'ponytail',
    collarType: 'folded',
    crossbody: true,
  },
  Callum: {
    coat: '#7ba7b6',
    pants: '#3a5464',
    skin: '#e0cca6',
    hair: '#3d5e70',
    boots: '#3a4a54',
    accent: '#f0c878',
    heightScale: 1.07,
    hairStyle: 'tousled',
    collarType: 'shirt',
    ghostly: true,
  },
};

function damp(current: number, target: number, lambda: number, dt: number): number {
  return THREE.MathUtils.lerp(current, target, 1 - Math.exp(-lambda * dt));
}

function createContactShadowTexture(): THREE.CanvasTexture {
  const c = document.createElement('canvas');
  c.width = 64;
  c.height = 64;
  const ctx = c.getContext('2d')!;
  const grad = ctx.createRadialGradient(32, 32, 4, 32, 32, 30);
  grad.addColorStop(0, 'rgba(6, 10, 14, 0.56)');
  grad.addColorStop(0.55, 'rgba(6, 10, 14, 0.24)');
  grad.addColorStop(1, 'rgba(6, 10, 14, 0)');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, 64, 64);
  const tex = new THREE.CanvasTexture(c);
  tex.needsUpdate = true;
  return tex;
}

/**
 * Stylized Indie 3D Hierarchical Skeletal Rigged Character (`pelvis -> spine -> chest -> neck -> head`,
 * sculpted multi-part hair/headgear, subtle facial features, articulated arms & legs, contact shadow,
 * and physical glowing 3D pocket radio).
 */
export class CharacterRig {
  public readonly id: CharacterId;
  public readonly root = new THREE.Group();

  private pelvis = new THREE.Group();
  private spine = new THREE.Group();
  private chest = new THREE.Group();
  private neck = new THREE.Group();
  private head = new THREE.Group();

  private shoulderL = new THREE.Group();
  private forearmL = new THREE.Group();
  private shoulderR = new THREE.Group();
  private forearmR = new THREE.Group();
  private handR = new THREE.Group();

  private hipL = new THREE.Group();
  private kneeL = new THREE.Group();
  private footL = new THREE.Group();
  private hipR = new THREE.Group();
  private kneeR = new THREE.Group();
  private footR = new THREE.Group();

  private radioGroup = new THREE.Group();
  private radioScreenMat: THREE.MeshStandardMaterial;
  private radioLight: THREE.PointLight;
  private selectRing: THREE.Mesh;

  private stridePhase = 0;
  private prevStepSin = 0;
  private idleTime = Math.random() * 10;
  private smoothSpeed = 0;
  private turnYaw = Math.PI * 0.42;
  private lookYaw = 0;
  private lookPitch = 0;
  private radioLift = 0;
  private sitBlend = 0;
  private interactBlend = 0;
  private materials: THREE.Material[] = [];
  private geometries: THREE.BufferGeometry[] = [];
  private textures: THREE.Texture[] = [];

  constructor(id: CharacterId) {
    this.id = id;
    const app = APPEARANCES[id];
    const seed = id.charCodeAt(0) * 131;

    const coatTex = createPainterlyFabricTexture(app.coat, seed + 1);
    const pantsTex = createPainterlyFabricTexture(app.pants, seed + 2);
    const accentTex = createPainterlyFabricTexture(app.accent, seed + 3);
    const shadowTex = createContactShadowTexture();
    this.textures.push(coatTex, pantsTex, accentTex, shadowTex);

    const makeMat = (opts: Parameters<typeof createPainterlyMaterial>[0]): THREE.Material => {
      const m = createPainterlyMaterial(opts);
      if (app.ghostly) {
        m.transparent = true;
        m.opacity = 0.68;
        m.emissive.setHex(0x88d4e8);
        m.emissiveIntensity = 0.45;
      }
      this.materials.push(m);
      return m;
    };

    const coatMat = makeMat({
      map: coatTex,
      roughness: 0.84,
      rimColor: app.ghostly ? 0xffd78e : 0x72b6ca,
      rimStrength: app.ghostly ? 0.65 : 0.28,
    });
    const pantsMat = makeMat({
      map: pantsTex,
      roughness: 0.9,
      rimColor: 0x5c8fa3,
      rimStrength: 0.18,
    });
    const skinMat = makeMat({
      color: app.skin,
      roughness: 0.72,
      rimColor: 0xffd0aa,
      rimStrength: 0.15,
    });
    const hairMat = makeMat({
      color: app.hair,
      roughness: 0.78,
      rimColor: 0x7ac2d6,
      rimStrength: 0.18,
    });
    const bootMat = makeMat({
      color: app.boots,
      roughness: 0.82,
      rimStrength: 0.1,
    });
    const accentMat = makeMat({
      map: accentTex,
      roughness: 0.8,
      rimColor: 0xffe4a0,
      rimStrength: 0.2,
    });
    const trimMat = makeMat({
      color: '#171e24',
      roughness: 0.7,
      rimStrength: 0.1,
    });

    const eyeMat = new THREE.MeshBasicMaterial({ color: 0x161d24 });
    const eyeSpecMat = new THREE.MeshBasicMaterial({ color: 0xe8f4f8 });
    this.radioScreenMat = new THREE.MeshStandardMaterial({
      color: 0x38f2c8,
      emissive: 0x38f2c8,
      emissiveIntensity: 2.2,
      roughness: 0.25,
    });
    const radioBodyMat = createPainterlyMaterial({ color: 0x222a30, roughness: 0.45, metalness: 0.55 });
    this.materials.push(eyeMat, eyeSpecMat, this.radioScreenMat, radioBodyMat);

    const addPart = (geo: THREE.BufferGeometry, mat: THREE.Material): THREE.Mesh => {
      this.geometries.push(geo);
      const mesh = new THREE.Mesh(geo, mat);
      mesh.castShadow = !app.ghostly;
      mesh.receiveShadow = true;
      return mesh;
    };

    const makeTapered = (
      rTop: number,
      rBot: number,
      len: number,
      mat: THREE.Material,
      originAtTop = true,
    ): THREE.Mesh => {
      const geo = new THREE.CylinderGeometry(rTop, rBot, len, 12);
      if (originAtTop) geo.translate(0, -len * 0.5, 0);
      return addPart(geo, mat);
    };

    this.root.scale.setScalar(app.heightScale);

    // Grounded soft contact shadow disc right beneath feet
    const contactGeo = new THREE.PlaneGeometry(0.96, 0.96);
    contactGeo.rotateX(-Math.PI / 2);
    const contactMat = new THREE.MeshBasicMaterial({
      map: shadowTex,
      transparent: true,
      depthWrite: false,
      opacity: app.ghostly ? 0.25 : 0.85,
    });
    this.geometries.push(contactGeo);
    this.materials.push(contactMat);
    const contactDisc = new THREE.Mesh(contactGeo, contactMat);
    contactDisc.position.y = 0.018;
    this.root.add(contactDisc);

    // Subtle ground highlight ring when hovered/focused as interactable
    const ringGeo = new THREE.RingGeometry(0.42, 0.52, 28);
    ringGeo.rotateX(-Math.PI / 2);
    const ringMat = new THREE.MeshBasicMaterial({
      color: 0x38f2c8,
      transparent: true,
      opacity: 0,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    this.selectRing = new THREE.Mesh(ringGeo, ringMat);
    this.selectRing.position.y = 0.03;
    this.root.add(this.selectRing);
    this.geometries.push(ringGeo);
    this.materials.push(ringMat);

    // Pelvis (`0.84m` standing hip pivot) + flared coat skirt hem
    this.pelvis.position.set(0, 0.84, 0);
    this.root.add(this.pelvis);

    const pelvisMesh = makeTapered(0.13, 0.14, 0.16, pantsMat, false);
    pelvisMesh.scale.set(1.12, 1, 0.82);
    this.pelvis.add(pelvisMesh);

    const coatHem = makeTapered(0.145, 0.182, 0.17, coatMat, false);
    coatHem.position.y = 0.025;
    coatHem.scale.set(1.18, 1, 0.86);
    this.pelvis.add(coatHem);

    // Spine -> Chest -> Neck -> Head
    this.spine.position.set(0, 0.08, 0);
    this.pelvis.add(this.spine);

    const torso = makeTapered(0.145, 0.138, 0.24, coatMat, false);
    torso.position.y = 0.11;
    torso.scale.set(1.16, 1, 0.82);
    this.spine.add(torso);

    // Front zipper / jacket placket + pocket trim
    const zipper = addPart(new THREE.BoxGeometry(0.022, 0.36, 0.015), trimMat);
    zipper.position.set(0, 0.17, 0.118);
    this.spine.add(zipper);

    this.chest.position.set(0, 0.23, 0);
    this.spine.add(this.chest);

    const chestMesh = makeTapered(0.168, 0.148, 0.23, coatMat, false);
    chestMesh.position.y = 0.1;
    chestMesh.scale.set(1.18, 1, 0.84);
    this.chest.add(chestMesh);

    // Collar style by character
    if (app.collarType === 'parka') {
      const collarBack = addPart(
        new THREE.CylinderGeometry(0.125, 0.135, 0.09, 12, 1, true, Math.PI * 0.45, Math.PI * 1.1),
        coatMat,
      );
      collarBack.position.set(0, 0.24, -0.01);
      collarBack.rotation.y = Math.PI;
      this.chest.add(collarBack);
      const collarTrim = addPart(new THREE.TorusGeometry(0.105, 0.026, 8, 16), accentMat);
      collarTrim.rotation.x = Math.PI / 2;
      collarTrim.position.set(0, 0.215, 0.008);
      this.chest.add(collarTrim);
    } else if (app.collarType === 'scarf') {
      const scarf = addPart(new THREE.TorusGeometry(0.115, 0.042, 10, 18), accentMat);
      scarf.rotation.x = Math.PI / 2;
      scarf.position.set(0, 0.22, 0.01);
      this.chest.add(scarf);
      const scarfTail = addPart(new THREE.BoxGeometry(0.068, 0.17, 0.03), accentMat);
      scarfTail.position.set(-0.055, 0.12, 0.125);
      scarfTail.rotation.z = 0.14;
      this.chest.add(scarfTail);
    } else if (app.collarType === 'shirt') {
      const tee = addPart(new THREE.CylinderGeometry(0.088, 0.095, 0.11, 10), accentMat);
      tee.position.set(0, 0.18, 0.048);
      this.chest.add(tee);
      const lapel = addPart(new THREE.TorusGeometry(0.105, 0.026, 8, 14), coatMat);
      lapel.rotation.x = Math.PI / 2;
      lapel.position.set(0, 0.215, 0.005);
      this.chest.add(lapel);
    } else {
      const collar = addPart(new THREE.TorusGeometry(0.108, 0.03, 8, 14), coatMat);
      collar.rotation.x = Math.PI / 2;
      collar.position.set(0, 0.218, 0.01);
      this.chest.add(collar);
    }

    // Backpacks / satchels
    if (app.daypack) {
      const pack = addPart(new THREE.BoxGeometry(0.22, 0.27, 0.12), accentMat);
      pack.position.set(0, 0.11, -0.155);
      this.chest.add(pack);
      const flap = addPart(new THREE.BoxGeometry(0.23, 0.08, 0.13), coatMat);
      flap.position.set(0, 0.21, -0.155);
      this.chest.add(flap);
    }
    if (app.crossbody) {
      const strap = addPart(new THREE.BoxGeometry(0.036, 0.34, 0.24), accentMat);
      strap.position.set(0, 0.11, 0);
      strap.rotation.z = -0.62;
      this.chest.add(strap);
      const pouch = addPart(new THREE.BoxGeometry(0.09, 0.16, 0.18), accentMat);
      pouch.position.set(0.18, -0.08, 0.02);
      this.pelvis.add(pouch);
    }

    // Neck & Head
    this.neck.position.set(0, 0.235, 0);
    this.chest.add(this.neck);
    const neckMesh = makeTapered(0.052, 0.062, 0.085, skinMat, false);
    neckMesh.position.y = 0.03;
    this.neck.add(neckMesh);

    this.head.position.set(0, 0.075, 0);
    this.neck.add(this.head);

    const cranium = addPart(new THREE.SphereGeometry(0.132, 16, 14), skinMat);
    cranium.scale.set(0.92, 1.08, 0.98);
    cranium.position.y = 0.12;
    this.head.add(cranium);

    // Subtle facial features (+Z faces forward)
    const nose = addPart(new THREE.ConeGeometry(0.02, 0.048, 6), skinMat);
    nose.rotation.x = Math.PI * 0.46;
    nose.position.set(0, 0.112, 0.128);
    this.head.add(nose);

    for (const side of [-1, 1]) {
      const eye = addPart(new THREE.SphereGeometry(0.015, 8, 8), eyeMat);
      eye.scale.set(0.95, 1.15, 0.7);
      eye.position.set(side * 0.042, 0.134, 0.114);
      this.head.add(eye);

      const spec = addPart(new THREE.SphereGeometry(0.0045, 6, 6), eyeSpecMat);
      spec.position.set(side * 0.045 + 0.004, 0.139, 0.124);
      this.head.add(spec);

      const brow = addPart(new THREE.BoxGeometry(0.036, 0.009, 0.012), hairMat);
      brow.position.set(side * 0.042, 0.16, 0.114);
      brow.rotation.z = side * -0.08;
      this.head.add(brow);
    }

    // Character-specific natural sculpted hair & headgear
    this.buildHair(app, addPart, makeTapered, hairMat, accentMat);

    // Arms (`shoulder -> upperArm -> forearm -> hand`) with subtle jacket cuffs
    const buildArm = (shoulder: THREE.Group, forearm: THREE.Group, hand: THREE.Group | null, side: -1 | 1) => {
      shoulder.position.set(side * 0.2, 0.195, 0);
      this.chest.add(shoulder);
      shoulder.add(makeTapered(0.052, 0.043, 0.24, coatMat, true));
      forearm.position.set(0, -0.23, 0);
      shoulder.add(forearm);
      forearm.add(makeTapered(0.042, 0.035, 0.22, coatMat, true));
      const cuff = makeTapered(0.039, 0.041, 0.04, accentMat, true);
      cuff.position.set(0, -0.19, 0);
      forearm.add(cuff);
      const fist = addPart(new THREE.SphereGeometry(0.036, 8, 8), skinMat);
      fist.position.set(0, -0.235, 0);
      forearm.add(fist);
      if (hand) {
        hand.position.set(0, -0.235, 0);
        forearm.add(hand);
      }
    };
    buildArm(this.shoulderL, this.forearmL, null, -1);
    buildArm(this.shoulderR, this.forearmR, this.handR, 1);

    // Physical 3D Pocket Radio tucked into right hand
    const radioBody = addPart(new THREE.BoxGeometry(0.08, 0.125, 0.04), radioBodyMat);
    radioBody.position.set(0, 0.02, 0.05);
    this.radioGroup.add(radioBody);

    const screen = addPart(new THREE.PlaneGeometry(0.06, 0.036), this.radioScreenMat);
    screen.position.set(0, 0.045, 0.072);
    this.radioGroup.add(screen);

    const antenna = makeTapered(0.004, 0.007, 0.22, trimMat, false);
    antenna.position.set(0.028, 0.18, 0.045);
    this.radioGroup.add(antenna);

    this.radioLight = new THREE.PointLight(0x38f2c8, 0, 2.8, 2);
    this.radioLight.position.set(0, 0.08, 0.15);
    this.radioGroup.add(this.radioLight);

    this.radioGroup.visible = false;
    this.handR.add(this.radioGroup);

    // Legs (`hip -> thigh -> knee -> shin -> boot`)
    const buildLeg = (hip: THREE.Group, knee: THREE.Group, foot: THREE.Group, side: -1 | 1) => {
      hip.position.set(side * 0.09, -0.02, 0);
      this.pelvis.add(hip);
      hip.add(makeTapered(0.068, 0.053, 0.39, pantsMat, true));
      knee.position.set(0, -0.38, 0);
      hip.add(knee);
      knee.add(makeTapered(0.051, 0.042, 0.37, pantsMat, true));
      foot.position.set(0, -0.36, 0);
      knee.add(foot);
      const bootAnkle = makeTapered(0.048, 0.052, 0.09, bootMat, false);
      bootAnkle.position.set(0, 0.015, 0);
      foot.add(bootAnkle);
      const boot = addPart(new THREE.BoxGeometry(0.092, 0.082, 0.19), bootMat);
      boot.position.set(0, -0.036, 0.042);
      foot.add(boot);
    };
    buildLeg(this.hipL, this.kneeL, this.footL, -1);
    buildLeg(this.hipR, this.kneeR, this.footR, 1);
  }

  private buildHair(
    app: CharacterAppearance,
    addPart: (geo: THREE.BufferGeometry, mat: THREE.Material) => THREE.Mesh,
    makeTapered: (rTop: number, rBot: number, len: number, mat: THREE.Material, originAtTop?: boolean) => THREE.Mesh,
    hairMat: THREE.Material,
    accentMat: THREE.Material,
  ): void {
    const cap = addPart(
      new THREE.SphereGeometry(0.138, 16, 12, 0, Math.PI * 2, 0, Math.PI * 0.62),
      hairMat,
    );
    cap.position.set(0, 0.132, -0.012);
    cap.rotation.x = -0.22;
    this.head.add(cap);

    if (app.hairStyle === 'bob') {
      // Windswept bob: side cheek panels + layered back nape + side-swept fringe
      for (const side of [-1, 1]) {
        const panel = addPart(new THREE.SphereGeometry(0.068, 10, 10), hairMat);
        panel.scale.set(0.68, 1.55, 1.12);
        panel.position.set(side * 0.098, 0.082, -0.025);
        panel.rotation.z = side * 0.12;
        this.head.add(panel);
      }
      const backBob = addPart(new THREE.SphereGeometry(0.125, 12, 10), hairMat);
      backBob.scale.set(1.02, 1.15, 0.72);
      backBob.position.set(0, 0.082, -0.075);
      this.head.add(backBob);

      const fringe = addPart(new THREE.SphereGeometry(0.078, 10, 8), hairMat);
      fringe.scale.set(1.25, 0.45, 0.62);
      fringe.position.set(0.028, 0.215, 0.082);
      fringe.rotation.set(0.28, 0, -0.22);
      this.head.add(fringe);
    } else if (app.hairStyle === 'tousled') {
      // Layered organic hair tufts sweeping across forehead & nape (no helmet ball)
      const tufts = [
        { x: -0.055, y: 0.225, z: 0.068, sx: 0.75, sy: 0.55, sz: 0.85, rz: 0.28 },
        { x: 0.032, y: 0.242, z: 0.055, sx: 0.92, sy: 0.65, sz: 0.85, rz: -0.22 },
        { x: 0.082, y: 0.205, z: 0.015, sx: 0.68, sy: 0.75, sz: 0.82, rz: -0.4 },
        { x: -0.088, y: 0.195, z: -0.025, sx: 0.68, sy: 0.82, sz: 0.85, rz: 0.35 },
        { x: 0, y: 0.125, z: -0.105, sx: 1.05, sy: 0.92, sz: 0.65, rz: 0 },
      ];
      for (const tf of tufts) {
        const puff = addPart(new THREE.SphereGeometry(0.062, 10, 8), hairMat);
        puff.scale.set(tf.sx, tf.sy, tf.sz);
        puff.position.set(tf.x, tf.y, tf.z);
        puff.rotation.z = tf.rz;
        this.head.add(puff);
      }
    } else if (app.hairStyle === 'ponytail') {
      const back = addPart(new THREE.SphereGeometry(0.118, 12, 10), hairMat);
      back.scale.set(0.95, 0.95, 0.72);
      back.position.set(0, 0.105, -0.072);
      this.head.add(back);

      const tail = makeTapered(0.044, 0.02, 0.18, hairMat, true);
      tail.position.set(0, 0.12, -0.145);
      tail.rotation.x = -0.34;
      this.head.add(tail);

      const fringe = addPart(new THREE.SphereGeometry(0.068, 10, 8), hairMat);
      fringe.scale.set(1.18, 0.42, 0.6);
      fringe.position.set(-0.025, 0.215, 0.08);
      fringe.rotation.z = 0.2;
      this.head.add(fringe);
    } else if (app.hairStyle === 'beanie') {
      // Warm burnt-amber knit beanie with folded ribbed cuff + dark hair tufts beneath
      const beanie = addPart(
        new THREE.SphereGeometry(0.142, 16, 12, 0, Math.PI * 2, 0, Math.PI * 0.54),
        accentMat,
      );
      beanie.position.set(0, 0.158, -0.015);
      beanie.rotation.x = -0.26;
      this.head.add(beanie);

      const cuff = addPart(new THREE.TorusGeometry(0.126, 0.026, 8, 18), accentMat);
      cuff.rotation.x = Math.PI / 2 - 0.26;
      cuff.position.set(0, 0.168, 0.002);
      this.head.add(cuff);
    }
  }

  public setWorldPos(x: number, y: number, z: number): void {
    this.root.position.set(x, y, z);
  }

  public setHighlighted(on: boolean): void {
    const mat = this.selectRing.material as THREE.MeshBasicMaterial;
    mat.opacity = on ? 0.72 : 0;
  }

  public update(input: RigUpdateInput): RigUpdateResult {
    const dt = Math.max(1 / 240, Math.min(0.1, input.dt));
    this.idleTime += dt;

    const absVx = Math.abs(input.vx);
    this.smoothSpeed = damp(this.smoothSpeed, absVx, 11, dt);
    const speedNorm = Math.min(1.35, this.smoothSpeed / 3.8);

    const desiredYaw = input.facing > 0 ? Math.PI * 0.42 : -Math.PI * 0.42;
    this.turnYaw = damp(this.turnYaw, desiredYaw, 10, dt);
    this.root.rotation.y = this.turnYaw;

    this.sitBlend = damp(this.sitBlend, input.sitting ? 1 : 0, 7, dt);
    this.interactBlend = damp(this.interactBlend, input.interacting ? 1 : 0, 12, dt);
    this.radioLift = damp(this.radioLift, input.holdingRadio ? 1 : 0, 9, dt);

    let footstepTriggered = false;
    if (speedNorm > 0.06 && this.sitBlend < 0.3) {
      this.stridePhase += dt * (4.8 + speedNorm * 4.4);
      const stepSin = Math.sin(this.stridePhase);
      if ((this.prevStepSin <= 0 && stepSin > 0) || (this.prevStepSin >= 0 && stepSin < 0)) {
        footstepTriggered = true;
      }
      this.prevStepSin = stepSin;
    } else {
      this.stridePhase +=
        (Math.round(this.stridePhase / Math.PI) * Math.PI - this.stridePhase) * Math.min(1, dt * 8);
      this.prevStepSin = Math.sin(this.stridePhase);
    }

    const s = Math.sin(this.stridePhase) * Math.min(1, speedNorm);
    const c = Math.cos(this.stridePhase) * Math.min(1, speedNorm);
    const breath = Math.sin(this.idleTime * 2.1);

    const walkBob = Math.abs(Math.sin(this.stridePhase)) * 0.048 * Math.min(1, speedNorm);
    this.pelvis.position.y =
      0.84 + walkBob - this.sitBlend * 0.34 - this.interactBlend * 0.14 + breath * 0.008;
    this.pelvis.rotation.z = s * 0.045;
    this.pelvis.rotation.y = c * 0.09;

    const speakPulse = input.speaking ? Math.sin(this.idleTime * 8.5) * 0.045 : 0;
    this.spine.rotation.x =
      0.05 * speedNorm + this.interactBlend * 0.24 - this.sitBlend * 0.1 + speakPulse * 0.4;
    this.chest.rotation.x = breath * 0.018;
    this.chest.rotation.y = -c * 0.11 + (input.speaking ? Math.sin(this.idleTime * 3.7) * 0.07 : 0);

    const legAmp = 0.62;
    this.hipL.rotation.x = THREE.MathUtils.lerp(s * legAmp, -1.35, this.sitBlend);
    this.hipR.rotation.x = THREE.MathUtils.lerp(-s * legAmp, -1.35, this.sitBlend);

    const kneeFlexL = Math.max(0, -c) * 0.72 + Math.max(0, s) * 0.12;
    const kneeFlexR = Math.max(0, c) * 0.72 + Math.max(0, -s) * 0.12;
    this.kneeL.rotation.x = THREE.MathUtils.lerp(kneeFlexL, 1.38, this.sitBlend);
    this.kneeR.rotation.x = THREE.MathUtils.lerp(kneeFlexR, 1.38, this.sitBlend);

    this.footL.rotation.x = -this.hipL.rotation.x * 0.35 - kneeFlexL * 0.25;
    this.footR.rotation.x = -this.hipR.rotation.x * 0.35 - kneeFlexR * 0.25;

    const armAmp = 0.48;
    const speakArmL = input.speaking ? -0.22 + Math.sin(this.idleTime * 6.4) * 0.18 : 0;
    this.shoulderL.rotation.x = THREE.MathUtils.lerp(
      -s * armAmp + speakArmL - this.interactBlend * 0.65,
      -0.65,
      this.sitBlend,
    );
    this.forearmL.rotation.x = THREE.MathUtils.lerp(
      -0.18 - Math.max(0, s) * 0.28 + (input.speaking ? -0.45 : 0),
      -0.72,
      this.sitBlend,
    );
    this.shoulderL.rotation.z = -0.07;

    const swingShoulderR = s * armAmp + (input.speaking ? Math.cos(this.idleTime * 5.8) * 0.14 : 0);
    const swingForearmR = -0.18 - Math.max(0, -s) * 0.28;
    this.shoulderR.rotation.x = THREE.MathUtils.lerp(swingShoulderR, -0.78, this.radioLift);
    this.forearmR.rotation.x = THREE.MathUtils.lerp(swingForearmR, -1.18, this.radioLift);
    this.shoulderR.rotation.z = THREE.MathUtils.lerp(0.07, -0.16, this.radioLift);

    this.radioGroup.visible = this.radioLift > 0.18;
    this.radioLight.intensity = this.radioLift * 1.45;
    if (this.radioGroup.visible) {
      const fNorm = input.radioFreqNorm ?? 0.3;
      const lockedTone = fNorm > 0.72;
      this.radioScreenMat.color.setHex(lockedTone ? 0xff5a36 : 0x38f2c8);
      this.radioScreenMat.emissive.setHex(lockedTone ? 0xff5a36 : 0x38f2c8);
      this.radioLight.color.setHex(lockedTone ? 0xff7048 : 0x38f2c8);
    }

    let targetYaw = 0;
    let targetPitch = 0;
    if (input.lookTarget) {
      const worldHead = new THREE.Vector3();
      this.head.getWorldPosition(worldHead);
      const dx = input.lookTarget.x - worldHead.x;
      const dy = input.lookTarget.y - worldHead.y;
      const dz = input.lookTarget.z - worldHead.z;
      const worldAngle = Math.atan2(dx, dz);
      let relYaw = worldAngle - this.root.rotation.y;
      while (relYaw > Math.PI) relYaw -= Math.PI * 2;
      while (relYaw < -Math.PI) relYaw += Math.PI * 2;
      targetYaw = THREE.MathUtils.clamp(relYaw, -0.82, 0.82);
      targetPitch = THREE.MathUtils.clamp(-Math.atan2(dy, Math.hypot(dx, dz)), -0.35, 0.35);
    }
    this.lookYaw = damp(this.lookYaw, targetYaw, 8, dt);
    this.lookPitch = damp(this.lookPitch, targetPitch, 8, dt);
    this.head.rotation.y = this.lookYaw;
    this.head.rotation.x = this.lookPitch + (input.speaking ? Math.sin(this.idleTime * 9.2) * 0.04 : 0);

    this.root.updateMatrixWorld(true);
    const headWorldPos = new THREE.Vector3();
    this.head.getWorldPosition(headWorldPos);
    headWorldPos.y += 0.28;

    const radioWorldPos = new THREE.Vector3();
    this.radioGroup.getWorldPosition(radioWorldPos);

    return {
      footstepTriggered,
      surface: input.surface,
      headWorldPos,
      radioWorldPos,
    };
  }

  public dispose(): void {
    for (const g of this.geometries) g.dispose();
    for (const m of this.materials) m.dispose();
    for (const t of this.textures) t.dispose();
  }
}
