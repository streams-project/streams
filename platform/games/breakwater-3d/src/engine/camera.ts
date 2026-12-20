import * as THREE from 'three';
import { STAGE_CAMERA_Z } from './layer_stage.js';

export interface CameraTargetInput {
  x: number;
  y: number;
  z: number;
  facing: 1 | -1;
  camTargetY: number;
  camDist: number;
  zoomBias?: number;
  shake?: number;
  craneLift?: number;
}

/**
 * Smooth low-FOV (`32°`) perspective rail camera tuned for multi-layer 2.5D Z-planes
 * (`z = -18`, `-7.5`, `-0.25`, `+1.15`, `+2.45`): subtle horizontal/vertical follow
 * parallax shifts foreground occluders & distant ridges without ever exposing borders.
 */
export class CameraRig {
  public readonly camera: THREE.PerspectiveCamera;
  private lookAheadX = 0.4;
  private curLook = new THREE.Vector3(0, -1.1, 0.2);
  private curPos = new THREE.Vector3(0, -0.35, STAGE_CAMERA_Z);
  private shakePhase = 0;

  constructor(aspect = 16 / 9) {
    this.camera = new THREE.PerspectiveCamera(32, aspect, 0.25, 160);
    this.camera.position.copy(this.curPos);
    this.camera.lookAt(this.curLook);
  }

  public setAspect(aspect: number): void {
    this.camera.aspect = aspect;
    this.camera.updateProjectionMatrix();
  }

  public snapTo(x: number, y: number, z: number, craneLift = 0): void {
    const safeX = THREE.MathUtils.clamp(x * 0.24, -2.05, 2.05);
    const safeY = THREE.MathUtils.clamp(y * 0.2, -1.05, 1.05);
    const dist = STAGE_CAMERA_Z + craneLift * 1.9;
    this.curLook.set(safeX, safeY + craneLift * 0.72, z * 0.12);
    this.curPos.set(safeX * 1.12, safeY + 0.16 + craneLift * 1.25, dist);
    this.camera.position.copy(this.curPos);
    this.camera.lookAt(this.curLook);
    this.camera.updateMatrixWorld();
  }

  public update(dt: number, target: CameraTargetInput): void {
    const safeDt = Math.max(1 / 240, Math.min(0.1, dt));
    this.shakePhase += safeDt * 38;

    const desiredAhead = target.facing * 0.6;
    this.lookAheadX += (desiredAhead - this.lookAheadX) * Math.min(1, safeDt * 2.6);

    const crane = THREE.MathUtils.clamp(target.craneLift ?? 0, 0, 1);
    const zoom = Math.max(0.84, Math.min(1.16, 1 - (target.zoomBias ?? 0) * 0.14));
    const baseDist = target.camDist > 16 ? target.camDist : STAGE_CAMERA_Z;
    const dist = baseDist * zoom + crane * 1.85;

    const desiredLookX = THREE.MathUtils.clamp(
      (target.x + this.lookAheadX) * 0.24,
      -2.05,
      2.05,
    );
    const desiredLookY = THREE.MathUtils.clamp(
      (target.y + target.camTargetY - 0.9) * 0.2 + crane * 0.68,
      -1.08,
      1.22,
    );

    const desiredPosX = desiredLookX * 1.16;
    const desiredPosY = desiredLookY + 0.16 + crane * 0.8;
    const desiredPosZ = dist;

    const smooth = Math.min(1, safeDt * 4.8);
    this.curLook.x += (desiredLookX - this.curLook.x) * smooth;
    this.curLook.y += (desiredLookY - this.curLook.y) * smooth;
    this.curLook.z += (0.2 - this.curLook.z) * smooth;

    this.curPos.x += (desiredPosX - this.curPos.x) * smooth;
    this.curPos.y += (desiredPosY - this.curPos.y) * smooth;
    this.curPos.z += (desiredPosZ - this.curPos.z) * smooth;

    const shake = target.shake ?? 0;
    const sx = shake > 0 ? Math.sin(this.shakePhase * 1.9) * shake * 0.16 : 0;
    const sy = shake > 0 ? Math.cos(this.shakePhase * 2.4) * shake * 0.1 : 0;

    this.camera.position.set(this.curPos.x + sx, this.curPos.y + sy, this.curPos.z);
    this.camera.lookAt(this.curLook.x + sx * 0.35, this.curLook.y + sy * 0.35, this.curLook.z);
    this.camera.updateMatrixWorld();
  }

  /** Projects a 3D world-space coordinate into 1280x720 HUD coordinates. */
  public projectToScreen(
    worldPos: THREE.Vector3,
    stageW = 1280,
    stageH = 720,
  ): { x: number; y: number; visible: boolean } {
    const p = worldPos.clone().project(this.camera);
    const visible = p.z >= -1 && p.z <= 1;
    return {
      x: (p.x * 0.5 + 0.5) * stageW,
      y: (-p.y * 0.5 + 0.5) * stageH,
      visible,
    };
  }
}
