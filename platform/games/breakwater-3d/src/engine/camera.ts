import * as THREE from 'three';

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
 * Smooth 2.5D diorama rail camera with look-ahead anticipation,
 * menu-to-gameplay crane-up transition, trauma shake, and screen projection.
 */
export class CameraRig {
  public readonly camera: THREE.PerspectiveCamera;
  private lookAheadX = 1.1;
  private curLook = new THREE.Vector3(-12, 2.2, 0);
  private curPos = new THREE.Vector3(-12, 5.2, 13.5);
  private shakePhase = 0;

  constructor(aspect = 16 / 9) {
    this.camera = new THREE.PerspectiveCamera(34, aspect, 0.25, 180);
    this.camera.position.copy(this.curPos);
    this.camera.lookAt(this.curLook);
  }

  public setAspect(aspect: number): void {
    this.camera.aspect = aspect;
    this.camera.updateProjectionMatrix();
  }

  public snapTo(x: number, y: number, z: number, craneLift = 0): void {
    this.curLook.set(x + 0.8, y + 1.35 + craneLift * 0.45, z);
    this.curPos.set(x + 0.6, y + 2.4 + craneLift, z + 11.4);
    this.camera.position.copy(this.curPos);
    this.camera.lookAt(this.curLook);
  }

  public update(dt: number, target: CameraTargetInput): void {
    const safeDt = Math.max(1 / 240, Math.min(0.1, dt));
    this.shakePhase += safeDt * 38;

    const desiredAhead = target.facing * 1.15;
    this.lookAheadX += (desiredAhead - this.lookAheadX) * Math.min(1, safeDt * 2.6);

    const crane = target.craneLift ?? 0;
    const zoom = Math.max(0.75, Math.min(1.25, 1 - (target.zoomBias ?? 0) * 0.16));
    const dist = target.camDist * zoom;

    const desiredLookX = target.x + this.lookAheadX * 0.65 - crane * 1.6;
    const desiredLookY = target.y + target.camTargetY + crane * 1.25;
    const desiredLookZ = target.z - crane * 2.2;

    const desiredPosX = desiredLookX + (target.facing * 0.28) + crane * 1.2;
    const desiredPosY = target.y + target.camTargetY + 1.25 + crane * 1.65;
    const desiredPosZ = target.z + dist + crane * 2.4;

    const smooth = Math.min(1, safeDt * 5.2);
    this.curLook.x += (desiredLookX - this.curLook.x) * smooth;
    this.curLook.y += (desiredLookY - this.curLook.y) * smooth;
    this.curLook.z += (desiredLookZ - this.curLook.z) * smooth;

    this.curPos.x += (desiredPosX - this.curPos.x) * smooth;
    this.curPos.y += (desiredPosY - this.curPos.y) * smooth;
    this.curPos.z += (desiredPosZ - this.curPos.z) * smooth;

    const shake = target.shake ?? 0;
    const sx = shake > 0 ? Math.sin(this.shakePhase * 1.9) * shake * 0.18 : 0;
    const sy = shake > 0 ? Math.cos(this.shakePhase * 2.4) * shake * 0.12 : 0;

    this.camera.position.set(this.curPos.x + sx, this.curPos.y + sy, this.curPos.z);
    this.camera.lookAt(this.curLook.x + sx * 0.4, this.curLook.y + sy * 0.4, this.curLook.z);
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
