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
 * Smooth 3D perspective camera (`FOV 34°`) calibrated for `24 × 13.5` painted relief dioramas:
 * gentle look-ahead + clamped travel inside the `10%` overscan window so parallax shifts foreground
 * displaced rock/pilings against distant mountains without ever revealing outer painting borders.
 */
export class CameraRig {
  public readonly camera: THREE.PerspectiveCamera;
  private lookAheadX = 0.4;
  private curLook = new THREE.Vector3(0, -1.2, 0.2);
  private curPos = new THREE.Vector3(0, -0.4, 18.8);
  private shakePhase = 0;

  constructor(aspect = 16 / 9) {
    this.camera = new THREE.PerspectiveCamera(34, aspect, 0.25, 160);
    this.camera.position.copy(this.curPos);
    this.camera.lookAt(this.curLook);
  }

  public setAspect(aspect: number): void {
    this.camera.aspect = aspect;
    this.camera.updateProjectionMatrix();
  }

  public snapTo(x: number, y: number, z: number, craneLift = 0): void {
    const safeX = THREE.MathUtils.clamp(x * 0.26, -2.2, 2.2);
    const safeY = THREE.MathUtils.clamp(y * 0.22, -1.1, 1.1);
    const dist = 17.6 + craneLift * 2.2;
    this.curLook.set(safeX, safeY + craneLift * 0.8, z * 0.15);
    this.curPos.set(safeX * 1.12, safeY + 0.18 + craneLift * 1.4, dist);
    this.camera.position.copy(this.curPos);
    this.camera.lookAt(this.curLook);
    this.camera.updateMatrixWorld();
  }

  public update(dt: number, target: CameraTargetInput): void {
    const safeDt = Math.max(1 / 240, Math.min(0.1, dt));
    this.shakePhase += safeDt * 38;

    const desiredAhead = target.facing * 0.65;
    this.lookAheadX += (desiredAhead - this.lookAheadX) * Math.min(1, safeDt * 2.6);

    const crane = THREE.MathUtils.clamp(target.craneLift ?? 0, 0, 1);
    const zoom = Math.max(0.84, Math.min(1.16, 1 - (target.zoomBias ?? 0) * 0.14));
    const baseDist = target.camDist > 14 ? target.camDist : 17.8;
    const dist = baseDist * zoom + crane * 2.1;

    // Clamped parallax window inside 10% diorama overscan (`26.4 x 14.85`)
    const desiredLookX = THREE.MathUtils.clamp(
      (target.x + this.lookAheadX) * 0.24,
      -2.25,
      2.25,
    );
    const desiredLookY = THREE.MathUtils.clamp(
      (target.y + target.camTargetY - 0.9) * 0.22 + crane * 0.72,
      -1.25,
      1.35,
    );

    const desiredPosX = desiredLookX * 1.18;
    const desiredPosY = desiredLookY + 0.18 + crane * 0.85;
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
